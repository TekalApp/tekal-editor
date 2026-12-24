//! 编码枚举。
//!
//! 枚举放在 core，使 `Document` 无需依赖 `tekal-encoding`；
//! 具体的字节编解码实现位于 `tekal-encoding`。

/// 文本编码。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Encoding {
    /// UTF-8，无 BOM。
    #[default]
    Utf8,
    /// UTF-8，带 BOM。
    Utf8Bom,
    /// UTF-16 小端，无 BOM。
    Utf16Le,
    /// UTF-16 大端，无 BOM。
    Utf16Be,
    /// UTF-16 小端，带 BOM。
    Utf16LeBom,
    /// UTF-16 大端，带 BOM。
    Utf16BeBom,
    /// UTF-7。
    Utf7,
    /// 日文 Shift_JIS。
    ShiftJis,
    /// 日文 EUC-JP。
    EucJp,
    /// 简体中文 GBK。
    Gbk,
    /// 繁体中文 Big5。
    Big5,
    /// Latin-1（ISO-8859-1）。
    Latin1,
    /// 跟随系统默认。
    SystemDefault,
}

impl Encoding {
    /// UI 显示名。
    pub fn label(&self) -> &'static str {
        match self {
            Encoding::Utf8 => "UTF-8",
            Encoding::Utf8Bom => "UTF-8 with BOM",
            Encoding::Utf16Le => "UTF-16 LE",
            Encoding::Utf16Be => "UTF-16 BE",
            Encoding::Utf16LeBom => "UTF-16 LE with BOM",
            Encoding::Utf16BeBom => "UTF-16 BE with BOM",
            Encoding::Utf7 => "UTF-7",
            Encoding::ShiftJis => "Japanese (Shift_JIS)",
            Encoding::EucJp => "Japanese (EUC-JP)",
            Encoding::Gbk => "Chinese Simplified (GBK)",
            Encoding::Big5 => "Chinese Traditional (Big5)",
            Encoding::Latin1 => "Western (Latin-1)",
            Encoding::SystemDefault => "System Default",
        }
    }

    /// 该编码是否携带 BOM。
    pub fn has_bom(&self) -> bool {
        matches!(
            self,
            Encoding::Utf8Bom | Encoding::Utf16LeBom | Encoding::Utf16BeBom
        )
    }

    /// 去掉 BOM 标记后的等价编码。
    pub fn without_bom(&self) -> Encoding {
        match self {
            Encoding::Utf8Bom => Encoding::Utf8,
            Encoding::Utf16LeBom => Encoding::Utf16Le,
            Encoding::Utf16BeBom => Encoding::Utf16Be,
            other => *other,
        }
    }

    /// 全部可选编码（供 UI 列举，按常用度排序）。
    pub fn all() -> &'static [Encoding] {
        &[
            Encoding::Utf8,
            Encoding::Utf8Bom,
            Encoding::Utf16Le,
            Encoding::Utf16LeBom,
            Encoding::Utf16Be,
            Encoding::Utf16BeBom,
            Encoding::Utf7,
            Encoding::ShiftJis,
            Encoding::EucJp,
            Encoding::Gbk,
            Encoding::Big5,
            Encoding::Latin1,
            Encoding::SystemDefault,
        ]
    }
}
