use std::ffi::CString;
use std::fs;
use std::mem::size_of;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use tekal_encoding::{decode, encode, Encoding};
use tekal_ffi::{
    tekal_doc_close, tekal_doc_delete, tekal_doc_insert, tekal_doc_is_dirty, tekal_doc_line_count,
    tekal_doc_line_span, tekal_doc_line_text, tekal_doc_offset, tekal_doc_open,
    tekal_doc_open_bytes, tekal_doc_position, tekal_doc_redo, tekal_doc_save, tekal_doc_undo,
    tekal_last_error, tekal_search_close, tekal_search_find_all, tekal_search_new,
    tekal_string_free, DocHandle, SessionHandle, TEKAL_ENCODING_UTF16_LE_BOM, TEKAL_EOL_CR,
    TEKAL_EOL_LF, TEKAL_ERR_ENCODING, TEKAL_ERR_INVALID_HANDLE, TEKAL_ERR_INVALID_RANGE,
    TEKAL_ERR_IO, TEKAL_ERR_UNSUPPORTED, TEKAL_OK, TEKAL_SEARCH_LITERAL, TEKAL_SEARCH_NUMBER_RANGE,
    TEKAL_SEARCH_REGEX,
};

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

struct TempPath(PathBuf);

impl Drop for TempPath {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

struct TempDir(PathBuf);

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn temp_path(label: &str) -> TempPath {
    let sequence = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    TempPath(std::env::temp_dir().join(format!(
        "tekal-ffi-{}-{sequence}-{label}",
        std::process::id()
    )))
}

fn temp_workspace(label: &str) -> TempDir {
    let sequence = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    TempDir(std::env::temp_dir().join(format!(
        "tekal-ffi-dir-{}-{sequence}-{label}",
        std::process::id()
    )))
}

fn c_path(path: &TempPath) -> CString {
    CString::new(path.0.to_str().expect("测试路径必须为 UTF-8")).expect("路径不得包含 NUL")
}

fn open_text(text: &str) -> DocHandle {
    let handle = tekal_doc_open_bytes(text.as_bytes().as_ptr(), text.len());
    assert_ne!(handle, 0, "打开文档失败: {}", last_error());
    handle
}

fn take_string(pointer: *mut u8, len: usize) -> String {
    if len == 0 {
        assert!(pointer.is_null());
        tekal_string_free(pointer, len);
        return String::new();
    }
    assert!(!pointer.is_null());
    // SAFETY: 测试只读取本 crate 返回且尚未释放的 `len` 个字节。
    let bytes = unsafe { std::slice::from_raw_parts(pointer, len) };
    let text = String::from_utf8(bytes.to_vec()).expect("输出必须为 UTF-8");
    tekal_string_free(pointer, len);
    text
}

fn line_text(handle: DocHandle, line: u32) -> String {
    let mut len = usize::MAX;
    let pointer = tekal_doc_line_text(handle, line, &mut len);
    take_string(pointer, len)
}

fn last_error() -> String {
    let mut len = usize::MAX;
    let pointer = tekal_last_error(&mut len);
    take_string(pointer, len)
}

fn take_offsets(pointer: *mut u64, count: usize) -> Vec<u64> {
    if count == 0 {
        assert!(pointer.is_null());
        tekal_string_free(pointer.cast(), 0);
        return Vec::new();
    }
    assert!(!pointer.is_null());
    // SAFETY: 测试只读取本 crate 返回且尚未释放的 `count` 个 `u64`。
    let offsets = unsafe { std::slice::from_raw_parts(pointer, count) }.to_vec();
    tekal_string_free(pointer.cast(), count * size_of::<u64>());
    offsets
}

fn new_search(pattern: &str, mode: i32, options: &str) -> SessionHandle {
    let handle = tekal_search_new(
        pattern.as_bytes().as_ptr(),
        pattern.len(),
        mode,
        options.as_bytes().as_ptr(),
        options.len(),
    );
    assert_ne!(handle, 0, "创建搜索会话失败: {}", last_error());
    handle
}

fn find_all(search: SessionHandle, document: DocHandle) -> Vec<u64> {
    let mut count = usize::MAX;
    let pointer = tekal_search_find_all(search, document, &mut count);
    take_offsets(pointer, count)
}

#[test]
fn document_editing_undo_and_line_access_work() {
    let document = open_text("ab\ncd");
    assert_eq!(tekal_doc_line_count(document), 2);
    assert_eq!(tekal_doc_is_dirty(document), 0);
    assert_eq!(line_text(document, 0), "ab");
    assert_eq!(line_text(document, 1), "cd");

    let mut start = u64::MAX;
    let mut end = u64::MAX;
    assert_eq!(
        tekal_doc_line_span(document, 0, &mut start, &mut end),
        TEKAL_OK
    );
    assert_eq!((start, end), (0, 3));
    assert_eq!(
        tekal_doc_line_span(document, 1, &mut start, &mut end),
        TEKAL_OK
    );
    assert_eq!((start, end), (3, 5));

    let insertion = "X";
    assert_eq!(
        tekal_doc_insert(document, 1, insertion.as_bytes().as_ptr(), insertion.len()),
        TEKAL_OK
    );
    assert_eq!(tekal_doc_is_dirty(document), 1);
    assert_eq!(line_text(document, 0), "aXb");

    assert_eq!(tekal_doc_undo(document), TEKAL_OK);
    assert_eq!(line_text(document, 0), "ab");
    assert_eq!(tekal_doc_is_dirty(document), 0);
    assert_eq!(tekal_doc_redo(document), TEKAL_OK);
    assert_eq!(line_text(document, 0), "aXb");

    assert_eq!(tekal_doc_delete(document, 1, 3), TEKAL_OK);
    assert_eq!(line_text(document, 0), "a");
    assert_eq!(tekal_doc_close(document), ());
    assert!(last_error().is_empty());
    tekal_doc_close(document);
    assert!(!last_error().is_empty());
}

#[test]
fn position_and_offset_use_utf16_columns() {
    let document = open_text("a😀b\n");
    let mut line = u32::MAX;
    let mut column = u32::MAX;
    assert_eq!(
        tekal_doc_position(document, 5, &mut line, &mut column),
        TEKAL_OK
    );
    assert_eq!((line, column), (0, 3));

    let mut offset = u64::MAX;
    assert_eq!(tekal_doc_offset(document, 0, 3, &mut offset), TEKAL_OK);
    assert_eq!(offset, 5);
    assert_eq!(tekal_doc_offset(document, 0, 4, &mut offset), TEKAL_OK);
    assert_eq!(offset, 6);
    assert_eq!(
        tekal_doc_position(document, u64::MAX, &mut line, &mut column),
        TEKAL_ERR_INVALID_RANGE
    );
    assert_eq!(
        tekal_doc_offset(document, 0, u32::MAX, &mut offset),
        TEKAL_ERR_INVALID_RANGE
    );
    tekal_doc_close(document);
}

#[test]
fn save_normalizes_eol_and_honors_bom() {
    let path = temp_path("save.txt");
    let document = open_text("a\r\nb\nc");
    let insertion = "!";
    assert_eq!(
        tekal_doc_insert(document, 1, insertion.as_bytes().as_ptr(), insertion.len()),
        TEKAL_OK
    );

    assert_eq!(
        tekal_doc_save(
            document,
            c_path(&path).as_ptr(),
            TEKAL_ENCODING_UTF16_LE_BOM,
            1,
            TEKAL_EOL_LF,
        ),
        TEKAL_OK
    );
    assert_eq!(tekal_doc_is_dirty(document), 0);
    let bytes = fs::read(&path.0).expect("保存文件必须存在");
    assert_eq!(&bytes[..2], &[0xff, 0xfe]);
    assert_eq!(
        decode(&bytes, Encoding::Utf16Le).expect("UTF-16 解码失败"),
        "a!\nb\nc"
    );

    assert_eq!(
        tekal_doc_save(
            document,
            c_path(&path).as_ptr(),
            tekal_ffi::TEKAL_ENCODING_UTF8,
            0,
            TEKAL_EOL_CR,
        ),
        TEKAL_OK
    );
    assert_eq!(
        fs::read(&path.0).expect("保存文件必须存在"),
        b"a!\rb\rc".as_slice()
    );

    let reopened = tekal_doc_open(c_path(&path).as_ptr());
    assert_ne!(reopened, 0, "重新打开失败: {}", last_error());
    assert_eq!(line_text(reopened, 0), "a!");
    assert_eq!(line_text(reopened, 1), "b");
    assert_eq!(line_text(reopened, 2), "c");
    tekal_doc_close(reopened);
    tekal_doc_close(document);
}

#[cfg(unix)]
#[test]
fn failed_save_preserves_original_and_dirty_state() {
    use std::os::unix::fs::PermissionsExt;

    let workspace = temp_workspace("save-permission");
    fs::create_dir(&workspace.0).expect("创建测试目录失败");
    let path = TempPath(workspace.0.join("save.txt"));
    fs::write(&path.0, b"original").expect("写入原文件失败");

    let document = open_text("changed");
    let insertion = "!";
    assert_eq!(
        tekal_doc_insert(document, 7, insertion.as_bytes().as_ptr(), insertion.len()),
        TEKAL_OK
    );
    assert_eq!(tekal_doc_is_dirty(document), 1);

    let original_permissions = fs::metadata(&workspace.0)
        .expect("读取目录权限失败")
        .permissions();
    let mut readonly = original_permissions.clone();
    readonly.set_mode(0o500);
    fs::set_permissions(&workspace.0, readonly).expect("设置目录只读失败");

    let result = tekal_doc_save(
        document,
        c_path(&path).as_ptr(),
        tekal_ffi::TEKAL_ENCODING_UTF8,
        0,
        TEKAL_EOL_LF,
    );
    fs::set_permissions(&workspace.0, original_permissions).expect("恢复目录权限失败");

    assert_eq!(result, TEKAL_ERR_IO);
    assert_eq!(
        fs::read(&path.0).expect("读取原文件失败"),
        b"original".as_slice()
    );
    assert_eq!(tekal_doc_is_dirty(document), 1);
    assert_eq!(fs::read_dir(&workspace.0).expect("读取目录失败").count(), 1);
    tekal_doc_close(document);
}

#[cfg(windows)]
#[test]
fn failed_save_preserves_readonly_original_and_dirty_state() {
    let workspace = temp_workspace("save-readonly");
    fs::create_dir(&workspace.0).expect("创建测试目录失败");
    let path = TempPath(workspace.0.join("save.txt"));
    fs::write(&path.0, b"original").expect("写入原文件失败");

    let document = open_text("changed");
    let insertion = "!";
    assert_eq!(
        tekal_doc_insert(document, 7, insertion.as_bytes().as_ptr(), insertion.len()),
        TEKAL_OK
    );

    let mut permissions = fs::metadata(&path.0)
        .expect("读取文件权限失败")
        .permissions();
    permissions.set_readonly(true);
    fs::set_permissions(&path.0, permissions).expect("设置文件只读失败");
    let result = tekal_doc_save(
        document,
        c_path(&path).as_ptr(),
        tekal_ffi::TEKAL_ENCODING_UTF8,
        0,
        TEKAL_EOL_LF,
    );
    let mut permissions = fs::metadata(&path.0)
        .expect("读取文件权限失败")
        .permissions();
    permissions.set_readonly(false);
    fs::set_permissions(&path.0, permissions).expect("恢复文件权限失败");

    assert_eq!(result, TEKAL_ERR_IO);
    assert_eq!(
        fs::read(&path.0).expect("读取原文件失败"),
        b"original".as_slice()
    );
    assert_eq!(tekal_doc_is_dirty(document), 1);
    tekal_doc_close(document);
}

#[test]
fn open_file_detects_utf16_bom() {
    let path = temp_path("utf16.txt");
    let bytes = encode("hi\n", Encoding::Utf16LeBom).expect("编码失败");
    fs::write(&path.0, bytes).expect("写入测试文件失败");
    let document = tekal_doc_open(c_path(&path).as_ptr());
    assert_ne!(document, 0, "打开 UTF-16 文件失败: {}", last_error());
    assert_eq!(line_text(document, 0), "hi");
    assert_eq!(tekal_doc_line_count(document), 2);
    tekal_doc_close(document);
}

#[test]
fn search_sessions_return_owned_offset_pairs() {
    let document = open_text("AaA");
    let literal = new_search("a", TEKAL_SEARCH_LITERAL, "");
    assert_eq!(find_all(literal, document), vec![0, 1, 1, 2, 2, 3]);
    tekal_search_close(literal);

    let insensitive = new_search("a", TEKAL_SEARCH_LITERAL, r#"{"case_sensitive":false}"#);
    assert_eq!(find_all(insensitive, document), vec![0, 1, 1, 2, 2, 3]);
    tekal_search_close(insensitive);

    let regex = new_search("a+", TEKAL_SEARCH_REGEX, r#"{"case_sensitive":false}"#);
    assert_eq!(find_all(regex, document), vec![0, 3]);
    tekal_search_close(regex);

    let empty = new_search("", TEKAL_SEARCH_LITERAL, "");
    assert!(find_all(empty, document).is_empty());
    tekal_search_close(empty);
    tekal_doc_close(document);
}

#[test]
fn number_range_options_default_when_missing_or_null() {
    let document = open_text("-1 0 1 5 10 11");
    for options in [r#"{}"#, r#"{"number_min":null,"number_max":null}"#] {
        let search = new_search("1-10", TEKAL_SEARCH_NUMBER_RANGE, options);
        assert_eq!(
            find_all(search, document),
            vec![5, 6, 7, 8, 9, 11],
            "选项: {options}"
        );
        tekal_search_close(search);
    }
    tekal_doc_close(document);
}

#[test]
fn number_range_options_override_pattern_bounds() {
    let document = open_text("-10 -1 0 1 5 10");
    let cases = [
        (r#"{"number_min":0,"number_max":0}"#, vec![7, 8]),
        (r#"{"number_min":-10,"number_max":-1}"#, vec![0, 3, 4, 6]),
        (
            r#"{"number_min":-9223372036854775808,"number_max":9223372036854775807}"#,
            vec![0, 3, 4, 6, 7, 8, 9, 10, 11, 12, 13, 15],
        ),
    ];

    for (options, expected) in cases {
        let search = new_search("1-10", TEKAL_SEARCH_NUMBER_RANGE, options);
        assert_eq!(find_all(search, document), expected, "选项: {options}");
        tekal_search_close(search);
    }
    tekal_doc_close(document);
}

#[test]
fn invalid_number_range_options_return_errors() {
    for pattern in ["1-10", ""] {
        for options in [
            r#"{"number_min":0}"#,
            r#"{"number_max":0}"#,
            r#"{"number_min":0,"number_max":null}"#,
            r#"{"number_min":null,"number_max":0}"#,
            r#"{"number_min":1,"number_max":0}"#,
        ] {
            let handle = tekal_search_new(
                pattern.as_bytes().as_ptr(),
                pattern.len(),
                TEKAL_SEARCH_NUMBER_RANGE,
                options.as_bytes().as_ptr(),
                options.len(),
            );
            let error = last_error();
            if handle != 0 {
                tekal_search_close(handle);
            }
            assert_eq!(handle, 0, "模式 {pattern:?}，选项 {options}，错误: {error}");
            assert!(error.contains("区间越界"), "错误: {error}");
        }
    }
}

#[test]
fn errors_are_reported_without_crossing_the_abi() {
    assert_eq!(tekal_doc_line_count(0), 0);
    assert!(!last_error().is_empty());
    let mut invalid_start = 0_u64;
    let mut invalid_end = 0_u64;
    assert_eq!(
        tekal_doc_line_span(0, 0, &mut invalid_start, &mut invalid_end,),
        TEKAL_ERR_INVALID_HANDLE
    );

    let document = open_text("a");
    let mut start = 0_u64;
    let mut end = 0_u64;
    assert_eq!(
        tekal_doc_line_span(document, 99, &mut start, &mut end),
        TEKAL_ERR_INVALID_RANGE
    );

    let invalid_utf8 = [0xff_u8];
    assert_eq!(
        tekal_doc_insert(document, 0, invalid_utf8.as_ptr(), invalid_utf8.len()),
        TEKAL_ERR_ENCODING
    );
    assert_eq!(
        tekal_doc_insert(document, 0, std::ptr::null(), 1),
        TEKAL_ERR_INVALID_RANGE
    );
    assert_eq!(
        tekal_doc_save(
            document,
            std::ptr::null(),
            TEKAL_ENCODING_UTF16_LE_BOM,
            0,
            TEKAL_EOL_LF,
        ),
        TEKAL_ERR_INVALID_RANGE
    );
    assert_eq!(
        tekal_doc_save(document, std::ptr::null(), 99, 0, TEKAL_EOL_LF,),
        TEKAL_ERR_INVALID_RANGE
    );

    let invalid_regex = "[";
    assert_eq!(
        tekal_search_new(
            invalid_regex.as_bytes().as_ptr(),
            invalid_regex.len(),
            TEKAL_SEARCH_REGEX,
            std::ptr::null(),
            0,
        ),
        0
    );
    assert!(!last_error().is_empty());
    assert_eq!(
        tekal_search_new(
            invalid_regex.as_bytes().as_ptr(),
            invalid_regex.len(),
            99,
            std::ptr::null(),
            0,
        ),
        0
    );
    assert_eq!(
        tekal_search_new(
            invalid_regex.as_bytes().as_ptr(),
            invalid_regex.len(),
            TEKAL_SEARCH_LITERAL,
            b"{".as_ptr(),
            1,
        ),
        0
    );

    let mut len = usize::MAX;
    assert!(tekal_doc_line_text(document, 0, std::ptr::null_mut()).is_null());
    assert!(tekal_last_error(std::ptr::null_mut()).is_null());
    let pointer = tekal_last_error(&mut len);
    assert!(!take_string(pointer, len).is_empty());
    tekal_doc_close(document);
}

#[test]
fn handles_are_tagged_and_not_reused() {
    let first = open_text("");
    let search = new_search("x", TEKAL_SEARCH_LITERAL, "");
    assert_ne!(first, search);
    assert_eq!(tekal_doc_line_count(search), 0);
    assert!(!last_error().is_empty());

    tekal_doc_close(first);
    let second = open_text("");
    assert_ne!(first, second);
    assert_eq!(tekal_doc_line_count(second), 1);
    tekal_doc_close(second);
    tekal_search_close(search);
}

#[test]
fn empty_inputs_and_empty_results_use_null_buffers() {
    let document = tekal_doc_open_bytes(std::ptr::null(), 0);
    assert_ne!(document, 0, "空文档打开失败: {}", last_error());
    assert_eq!(tekal_doc_line_count(document), 1);
    assert!(line_text(document, 0).is_empty());
    assert_eq!(tekal_doc_insert(document, 0, std::ptr::null(), 0), TEKAL_OK);

    let search = new_search("", TEKAL_SEARCH_LITERAL, "");
    assert!(find_all(search, document).is_empty());
    tekal_search_close(search);
    tekal_doc_close(document);

    let mut len = usize::MAX;
    assert!(tekal_last_error(&mut len).is_null());
    assert_eq!(len, 0);
    tekal_string_free(std::ptr::null_mut(), 0);
}

#[test]
fn invalid_save_encoding_returns_unsupported() {
    let path = temp_path("invalid-encoding.txt");
    let document = open_text("a");
    assert_eq!(
        tekal_doc_save(document, c_path(&path).as_ptr(), 99, 0, TEKAL_EOL_LF,),
        TEKAL_ERR_UNSUPPORTED
    );
    tekal_doc_close(document);
}
