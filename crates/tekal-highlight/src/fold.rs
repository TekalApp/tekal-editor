//! 基于缩进的折叠区间计算（与语言无关）。

/// 折叠区间。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FoldRegion {
    /// 区域内**第一行**的行号（不含开启块的那一行）。
    pub start_line: u32,
    /// 区域内**最后一行**的行号（空行会被裁掉）。
    pub end_line: u32,
    /// 区域首行的缩进层级（空白字符个数，制表符按 1 计）。
    pub indent: usize,
}

/// 基于缩进计算可折叠区域。
///
/// ## 约定
///
/// - `start_line` 是区域**内容的第一行**，也就是「开启块的那一行」的下一行；
/// - `end_line` 是区域内最后一个**非空行**（尾部空行不计入）；
/// - `indent` 是区域首行的缩进层级。
///
/// ## 规则
///
/// 某行的缩进**大于**前一个非空行的缩进时，开启一个区域；区域在下一个
/// 「缩进小于等于开启行缩进」的行处结束。空行既不参与缩进比较，
/// 也不会打断区域。区域之间互不重叠，并按起始行升序返回。
///
/// 举例（行号在左侧）：
///
/// ```text
/// 0 | fn main() {        <- 开启块
/// 1 |     let x = 1;     <- 区域首行
/// 2 |     if x {         <- 更深的一层，不单独开启区域（保证不重叠）
/// 3 |         work();    <- 更深的一层
/// 4 |     }              <- 空行不影响区域
/// 5 | }                  <- 区域结束
/// ```
///
/// 上例得到一个区域：`start_line = 1`、`end_line = 3`、`indent = 4`。
pub fn compute_fold_regions(lines: &[&str]) -> Vec<FoldRegion> {
    struct OpenRegion {
        start: usize,
        parent_indent: usize,
        content_indent: usize,
    }

    let mut regions: Vec<FoldRegion> = Vec::new();
    let mut open: Vec<OpenRegion> = Vec::new();
    // 上一行非空行：(行号, 缩进)
    let mut previous: Option<(usize, usize)> = None;

    for (index, line) in lines.iter().enumerate() {
        if line.trim().is_empty() {
            // 空行不参与缩进比较，也不打断区域。
            continue;
        }
        let indent = measure_indent(line);

        // 关闭已经结束的区域。
        loop {
            let should_close = match open.last() {
                Some(region) => indent <= region.parent_indent,
                None => false,
            };
            if !should_close {
                break;
            }
            let finished = open.pop().expect("open 栈非空");
            let end = previous.map(|(row, _)| row).unwrap_or(finished.start);
            if end >= finished.start {
                regions.push(FoldRegion {
                    start_line: finished.start as u32,
                    end_line: end as u32,
                    indent: finished.content_indent,
                });
            }
        }

        // 开启新区域：缩进比上一行非空行更深；已有未结束的区域时不再嵌套，
        // 以保证返回的区域互不重叠。
        if open.is_empty() {
            if let Some((_, parent_indent)) = previous {
                if indent > parent_indent {
                    open.push(OpenRegion {
                        start: index,
                        parent_indent,
                        content_indent: indent,
                    });
                }
            }
        }
        previous = Some((index, indent));
    }

    // 文件结束：关闭剩余区域。
    while let Some(finished) = open.pop() {
        let end = previous.map(|(row, _)| row).unwrap_or(finished.start);
        if end >= finished.start {
            regions.push(FoldRegion {
                start_line: finished.start as u32,
                end_line: end as u32,
                indent: finished.content_indent,
            });
        }
    }

    regions
}

/// 计算一行的缩进层级：前导空白字符的个数（制表符按 1 计）。
fn measure_indent(line: &str) -> usize {
    line.chars().take_while(|c| c.is_whitespace()).count()
}
