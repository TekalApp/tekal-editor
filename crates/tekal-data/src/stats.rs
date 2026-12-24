//! 列数值统计。

/// 单列统计结果。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ColumnStats {
    /// 该列中可解析为数字的非空单元格数量。
    pub count: usize,
    /// 是否所有非空单元格都能解析为数字。
    pub numeric: bool,
    /// 数值单元格之和。
    pub sum: f64,
    /// 平均值；`count` 为 0 时为 0.0。
    pub mean: f64,
    /// 最小值；`count` 为 0 时为 0.0。
    pub min: f64,
    /// 最大值；`count` 为 0 时为 0.0。
    pub max: f64,
}

/// 统计指定列的数值信息。
///
/// - 长度为 0 的单元格被跳过：不计入 `count`，也不计入 `sum`；
/// - `numeric` 仅在所有非空单元格都能解析为数字时为 `true`；
/// - 列索引在所有行中都越界（或行集合为空）时返回 `None`。
pub fn column_stats(rows: &[Vec<String>], col: usize) -> Option<ColumnStats> {
    if rows.is_empty() {
        return None;
    }
    let mut reachable = false;
    for row in rows {
        if col < row.len() {
            reachable = true;
            break;
        }
    }
    if !reachable {
        return None;
    }

    let mut count = 0usize;
    let mut sum = 0.0f64;
    let mut min = f64::INFINITY;
    let mut max = f64::NEG_INFINITY;
    let mut numeric = true;

    for row in rows {
        let cell = match row.get(col) {
            Some(value) => value.trim(),
            None => continue,
        };
        if cell.is_empty() {
            continue;
        }
        match parse_number(cell) {
            Some(value) => {
                count += 1;
                sum += value;
                if value < min {
                    min = value;
                }
                if value > max {
                    max = value;
                }
            }
            None => numeric = false,
        }
    }

    let (min, max) = if count == 0 { (0.0, 0.0) } else { (min, max) };
    let mean = if count == 0 { 0.0 } else { sum / count as f64 };
    Some(ColumnStats {
        count,
        numeric,
        sum,
        mean,
        min,
        max,
    })
}

/// 解析数字：优先整数，其次有限浮点数。
fn parse_number(text: &str) -> Option<f64> {
    if text.is_empty() {
        return None;
    }
    if let Ok(v) = text.parse::<i64>() {
        return Some(v as f64);
    }
    match text.parse::<f64>() {
        Ok(v) if v.is_finite() => Some(v),
        _ => None,
    }
}
