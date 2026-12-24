//! 编码检测。
//!
//! 检测优先级：BOM → UTF-16 启发式 → 严格 UTF-8 → 传统多字节编码 → Latin-1。

use std::cmp::Ordering;
use std::collections::HashSet;
use std::sync::OnceLock;

use encoding_rs::{BIG5, EUC_JP, GBK, SHIFT_JIS};

use crate::bom::bom_bytes;
use crate::convert::is_valid_utf8;
use crate::Encoding;

/// 一次编码检测的结果。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Detection {
    /// 检测到的编码。
    ///
    /// 带 BOM 的文件返回**不含 BOM 变体**的基础编码（如 `Encoding::Utf8`），
    /// 是否带 BOM 由 [`had_bom`](Detection::had_bom) 单独给出；
    /// 这样保存时可以用「编码 + BOM 开关」两个独立参数表达。
    pub encoding: Encoding,
    /// 置信度，取值范围 0.0 - 1.0。
    pub confidence: f32,
    /// 原始字节是否以 BOM 开头。
    pub had_bom: bool,
}

/// 检测字节序列的编码。
///
/// 空输入返回 `Encoding::Utf8`、置信度 0.5。
pub fn detect(bytes: &[u8]) -> Detection {
    let mut all = detect_all(bytes);
    if all.is_empty() {
        Detection {
            encoding: Encoding::Utf8,
            confidence: 0.5,
            had_bom: false,
        }
    } else {
        all.remove(0)
    }
}

/// 列出全部候选编码，按置信度降序排列，检测结果（赢家）永远排在最前。
pub fn detect_all(bytes: &[u8]) -> Vec<Detection> {
    if bytes.is_empty() {
        return vec![Detection {
            encoding: Encoding::Utf8,
            confidence: 0.5,
            had_bom: false,
        }];
    }

    let bom = detect_bom(bytes);
    let utf16 = utf16_heuristic(bytes);
    let legacy = legacy_candidates(bytes);
    let winner = pick_winner(bytes, bom, utf16, &legacy);

    let mut candidates: Vec<Detection> = Vec::new();
    if let Some((base, variant)) = bom {
        candidates.push(Detection {
            encoding: base,
            confidence: 1.0,
            had_bom: true,
        });
        // BOM 变体也作为候选提供，便于界面直接切换
        candidates.push(Detection {
            encoding: variant,
            confidence: 0.99,
            had_bom: true,
        });
    }
    if bom.is_none() {
        if let Some(item) = utf16 {
            candidates.push(item);
        }
    }
    if is_valid_utf8(bytes) {
        candidates.push(Detection {
            encoding: Encoding::Utf8,
            confidence: 0.95,
            had_bom: false,
        });
    }
    for item in &legacy {
        candidates.push(item.detection);
    }
    candidates.push(Detection {
        encoding: Encoding::Latin1,
        confidence: 0.3,
        had_bom: false,
    });

    // 去掉与赢家重复的条目，并保证其它候选的置信度严格低于赢家
    let ceiling = (winner.confidence - 0.001).max(0.0);
    let mut result: Vec<Detection> = Vec::with_capacity(candidates.len());
    for item in candidates {
        if item.encoding == winner.encoding && item.confidence == winner.confidence {
            continue;
        }
        let mut item = item;
        if item.confidence > ceiling {
            item.confidence = ceiling;
        }
        result.push(item);
    }
    result.sort_by(|a, b| {
        b.confidence
            .partial_cmp(&a.confidence)
            .unwrap_or(Ordering::Equal)
    });
    result.insert(0, winner);
    result
}

/// 按优先级选出检测结果（赢家）。
fn pick_winner(
    bytes: &[u8],
    bom: Option<(Encoding, Encoding)>,
    utf16: Option<Detection>,
    legacy: &[LegacyCandidate],
) -> Detection {
    if let Some((base, _)) = bom {
        return Detection {
            encoding: base,
            confidence: 1.0,
            had_bom: true,
        };
    }
    // UTF-16 必须在严格 UTF-8 之前：无 BOM 的 UTF-16 文本在字节层面常常也是合法 UTF-8
    if let Some(item) = utf16 {
        return item;
    }
    if is_valid_utf8(bytes) {
        return Detection {
            encoding: Encoding::Utf8,
            confidence: 0.95,
            had_bom: false,
        };
    }
    if is_binary_garbage(bytes) {
        return Detection {
            encoding: Encoding::Latin1,
            confidence: 0.3,
            had_bom: false,
        };
    }
    if let Some(best) = legacy_best(legacy) {
        return best.detection;
    }
    Detection {
        encoding: Encoding::Latin1,
        confidence: 0.3,
        had_bom: false,
    }
}

/// 判断无效字节序列是否更像二进制数据：非文本控制字节占比至少为 25%。
fn is_binary_garbage(bytes: &[u8]) -> bool {
    let controls = bytes
        .iter()
        .filter(|&&byte| byte.is_ascii_control() && !matches!(byte, b'\t' | b'\n' | b'\r'))
        .count();
    !bytes.is_empty() && controls >= bytes.len().div_ceil(4)
}

/// 检测 BOM，返回（基础编码，带 BOM 的变体）。
fn detect_bom(bytes: &[u8]) -> Option<(Encoding, Encoding)> {
    const PAIRS: [(Encoding, Encoding); 3] = [
        (Encoding::Utf8, Encoding::Utf8Bom),
        (Encoding::Utf16Le, Encoding::Utf16LeBom),
        (Encoding::Utf16Be, Encoding::Utf16BeBom),
    ];
    for (base, variant) in PAIRS {
        if let Some(bom) = bom_bytes(base) {
            if bytes.starts_with(bom) {
                return Some((base, variant));
            }
        }
    }
    None
}

/// 奇偶偏移上的字节统计。
#[derive(Debug, Clone, Copy, Default)]
struct ParityStats {
    /// 该偏移上的字节总数。
    total: usize,
    /// 其中属于可打印 ASCII / 空白字符的字节数。
    ascii: usize,
    /// 其中为零字节的个数（由 `memchr` 统计）。
    zero: usize,
}

/// UTF-16 启发式检测。
///
/// 规则：若内容长度为偶数，且零字节集中在某一个奇偶偏移上，而 ASCII 字符集中在
/// 另一个偏移上，则判定为 UTF-16——ASCII 字符位于偶数偏移时是 UTF-16LE，
/// 位于奇数偏移时是 UTF-16BE。
fn utf16_heuristic(bytes: &[u8]) -> Option<Detection> {
    if bytes.len() < 2 || bytes.len() % 2 != 0 {
        return None;
    }
    let mut stats = [ParityStats::default(); 2];
    for (index, &byte) in bytes.iter().enumerate() {
        let slot = &mut stats[index & 1];
        slot.total += 1;
        if is_ascii_text(byte) {
            slot.ascii += 1;
        }
    }
    // 用 memchr 统计零字节（UTF-16 文本中高位字节为 0 的比例很高）
    for position in memchr::memchr_iter(0, bytes) {
        stats[position & 1].zero += 1;
    }

    let even = stats[0];
    let odd = stats[1];
    // UTF-16LE：ASCII 在偶数偏移，零字节在奇数偏移
    if odd.zero > 0
        && even.ascii > odd.ascii
        && odd.zero * 2 >= odd.total
        && even.ascii * 2 >= even.total
        && utf16_quality_ok(bytes, true)
    {
        return Some(Detection {
            encoding: Encoding::Utf16Le,
            confidence: 0.85,
            had_bom: false,
        });
    }
    // UTF-16BE：零字节在偶数偏移，ASCII 在奇数偏移
    if even.zero > 0
        && odd.ascii > even.ascii
        && even.zero * 2 >= even.total
        && odd.ascii * 2 >= odd.total
        && utf16_quality_ok(bytes, false)
    {
        return Some(Detection {
            encoding: Encoding::Utf16Be,
            confidence: 0.85,
            had_bom: false,
        });
    }
    None
}

/// 字节是否属于「可打印 ASCII 或空白」。
fn is_ascii_text(byte: u8) -> bool {
    (0x20..=0x7E).contains(&byte) || byte == b'\t' || byte == b'\r' || byte == b'\n'
}

/// 按 UTF-16 解码后的内容是否足够「像文本」（坏字符不超过 20%）。
fn utf16_quality_ok(bytes: &[u8], little_endian: bool) -> bool {
    let units: Vec<u16> = bytes
        .chunks_exact(2)
        .map(|pair| {
            if little_endian {
                u16::from_le_bytes([pair[0], pair[1]])
            } else {
                u16::from_be_bytes([pair[0], pair[1]])
            }
        })
        .collect();
    let mut total = 0usize;
    let mut bad = 0usize;
    for item in char::decode_utf16(units.iter().copied()) {
        total += 1;
        match item {
            Ok(ch) if is_bad_char(ch) => bad += 1,
            Ok(_) => {}
            Err(_) => bad += 1,
        }
    }
    total > 0 && bad * 5 <= total
}

/// 字符是否属于「解码错误」特征：替换符或除制表/换行外的控制字符。
fn is_bad_char(ch: char) -> bool {
    ch == '\u{FFFD}' || (ch.is_control() && !matches!(ch, '\t' | '\n' | '\r'))
}

/// 传统多字节编码的候选结果。
#[derive(Debug, Clone, Copy)]
struct LegacyCandidate {
    detection: Detection,
    /// 解码错误率：替换符与控制字符占解码结果的比例。
    error_rate: f32,
    /// 语言可信度：解码结果中「常用字」的比例。
    plausibility: f32,
}

/// 对传统多字节编码逐个打分。
fn legacy_candidates(bytes: &[u8]) -> Vec<LegacyCandidate> {
    let has_high_bytes = bytes.iter().any(|&byte| byte >= 0x80);
    let candidates = [
        (Encoding::ShiftJis, SHIFT_JIS, japanese_chars()),
        (Encoding::EucJp, EUC_JP, japanese_chars()),
        (Encoding::Gbk, GBK, simplified_chars()),
        (Encoding::Big5, BIG5, traditional_chars()),
    ];
    let mut result = Vec::with_capacity(candidates.len());
    for (encoding, target, common) in candidates {
        let (text, _) = target.decode_without_bom_handling(bytes);
        let error_rate = error_rate(&text);
        let plausibility = plausibility(&text, common);
        // 纯 ASCII 输入无法在传统编码之间区分，置信度相应压低
        let base = if has_high_bytes { 0.9 } else { 0.45 };
        let confidence = (base * (1.0 - error_rate) * (0.25 + 0.75 * plausibility)).clamp(0.0, 1.0);
        result.push(LegacyCandidate {
            detection: Detection {
                encoding,
                confidence,
                had_bom: false,
            },
            error_rate,
            plausibility,
        });
    }
    result
}

/// 选出最好的传统编码候选：错误率最低者优先，错误率相同时语言可信度高者优先。
fn legacy_best(candidates: &[LegacyCandidate]) -> Option<&LegacyCandidate> {
    let mut best: Option<&LegacyCandidate> = None;
    for candidate in candidates {
        best = Some(match best {
            None => candidate,
            Some(current) => {
                let better = candidate.error_rate < current.error_rate - 1e-6
                    || ((candidate.error_rate - current.error_rate).abs() <= 1e-6
                        && candidate.plausibility > current.plausibility + 1e-6);
                if better {
                    candidate
                } else {
                    current
                }
            }
        });
    }
    best
}

/// 解码结果的错误率。
fn error_rate(text: &str) -> f32 {
    let mut total = 0usize;
    let mut bad = 0usize;
    for ch in text.chars() {
        total += 1;
        if is_bad_char(ch) {
            bad += 1;
        }
    }
    if total == 0 {
        return 0.0;
    }
    bad as f32 / total as f32
}

/// 语言可信度：解码结果中非 ASCII 字母里属于常用字的比例。
fn plausibility(text: &str, common: &HashSet<char>) -> f32 {
    let mut total = 0usize;
    let mut hit = 0usize;
    for ch in text.chars() {
        if ch.is_ascii() || !ch.is_alphanumeric() {
            continue;
        }
        total += 1;
        if common.contains(&ch) {
            hit += 1;
        }
    }
    if total == 0 {
        return 1.0;
    }
    hit as f32 / total as f32
}

/// 简体中文常用字（用于 GBK 解码结果的可信度评估）。
const COMMON_SIMPLIFIED: &str = concat!(
    "的一是了我不人在他有这个上们来到时大地为子中你说生国年着就那和要她出也得里后自以会家可下而",
    "过天去能对小多然于心学么之都好看起发当没成只如事把还用第样道想作种开美总从无情己面最女但现",
    "前些所同日本工电二三四五六七八九十什么已经时候让先动手更点位问果意明世定相次用身头走真至或",
    "物几处向名各民权关内数机反场件建发展经济政治教育科技文化卫生农业商业金融保险银行证券股票",
    "基金投资企业公司集团项目产品服务质量管理制度系统平台数据信息网络程序软件应用硬件设备移动端",
    "手机电脑视频音频图片声音文字编辑器窗口菜单文件目录设置帮助关于支持优先级待处理完成结果状态",
    "错误提示消息通知确认取消返回简体中文编码测试文字符串编码转换检测识别"
);

/// 繁体中文常用字（用于 Big5 解码结果的可信度评估）。
const COMMON_TRADITIONAL: &str = concat!(
    "的一是了我不人在他有這個上們來到時大地為子中你說生國年著就那和要她出也得裡後自以會家可下而",
    "過天去能對小多然於心學麼之都好看起發當沒成只如事把還用第樣道想作種開美總從無情己面最女但現",
    "前些所同日本工電二三四五六七八九十什麼已經時候讓先動手更點位問果意明世定相次用身頭走真至或",
    "物幾處向名各民權關內數機反場件建發展經濟政治教育科技文化衛生農業商業金融保險銀行證券股票",
    "基金投資企業公司集團項目產品服務質量管理制度系統平臺數據信息網絡程序軟體應用硬體設備移動端",
    "手機電腦視頻音頻圖片聲音文字編輯器窗口菜單檔案目錄設定幫助關於支援優先級待處理完成結果狀態",
    "錯誤提示訊息通知確認取消返回繁體中文編碼測試字元串編碼轉換偵測識別"
);

/// 日文常用汉字（假名由 `japanese_chars` 另行补充）。
const COMMON_JAPANESE: &str = concat!(
    "日本語文字時間人年月火水木金土山川大小中上下左右前後新人今東京者行方見食飲買売車電話番",
    "号銀行会社学校大学生先生生活働体員医者事自部県市町村区州都府県庁開閉書読話思覚分別手目",
    "耳口心力曜期毎週年半全高安新旧長短多少白黒赤青緑黄誰彼何私貴先生朋友家族時間場所方法",
    "意味言葉使役行動活動状態結果情報技術研究開発設計製作管理運用保守試験確認"
);

static SIMPLIFIED: OnceLock<HashSet<char>> = OnceLock::new();
static TRADITIONAL: OnceLock<HashSet<char>> = OnceLock::new();
static JAPANESE: OnceLock<HashSet<char>> = OnceLock::new();

/// 简体中文常用字集合。
fn simplified_chars() -> &'static HashSet<char> {
    SIMPLIFIED.get_or_init(|| COMMON_SIMPLIFIED.chars().collect())
}

/// 繁体中文常用字集合。
fn traditional_chars() -> &'static HashSet<char> {
    TRADITIONAL.get_or_init(|| COMMON_TRADITIONAL.chars().collect())
}

/// 日文常用字符集合（含平假名、片假名与半角片假名）。
fn japanese_chars() -> &'static HashSet<char> {
    JAPANESE.get_or_init(|| {
        let mut set: HashSet<char> = COMMON_JAPANESE.chars().collect();
        for range in 0x3041u32..=0x309Fu32 {
            if let Some(ch) = char::from_u32(range) {
                set.insert(ch);
            }
        }
        for range in 0x30A0u32..=0x30FFu32 {
            if let Some(ch) = char::from_u32(range) {
                set.insert(ch);
            }
        }
        for range in 0xFF66u32..=0xFF9Fu32 {
            if let Some(ch) = char::from_u32(range) {
                set.insert(ch);
            }
        }
        set
    })
}
