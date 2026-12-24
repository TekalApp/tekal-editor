//! 差异比较前的行归一化。

/// 差异比较选项。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DiffOptions {
    /// 忽略行首空白。
    pub ignore_leading_whitespace: bool,
    /// 忽略行尾空白。
    pub ignore_trailing_whitespace: bool,
    /// 忽略全部空白（优先级高于前两项）。
    pub ignore_all_whitespace: bool,
    /// 忽略大小写。
    pub ignore_case: bool,
}

/// 按选项归一化一行文本，用于差异比较。
///
/// 处理顺序：忽略全部空白 → 裁剪首尾空白 → 转换为小写。
/// 该函数是幂等的：对归一化结果再次归一化不会改变内容。
pub fn normalize_line(s: &str, opts: DiffOptions) -> String {
    let mut out: String = if opts.ignore_all_whitespace {
        s.chars().filter(|c| !c.is_whitespace()).collect()
    } else {
        let trimmed = if opts.ignore_leading_whitespace {
            s.trim_start()
        } else {
            s
        };
        let trimmed = if opts.ignore_trailing_whitespace {
            trimmed.trim_end()
        } else {
            trimmed
        };
        trimmed.to_string()
    };
    if opts.ignore_case {
        out = out.to_lowercase();
    }
    out
}
