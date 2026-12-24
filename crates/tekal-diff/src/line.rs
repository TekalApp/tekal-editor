//! 行级差异比较。
//!
//! 算法说明：采用「耐心 diff（patience diff）」+「Myers O(ND)」组合。
//!
//! 1. 先裁剪公共前后缀；
//! 2. 在两侧唯一出现的公共行上建立锚点（锚点集合取位置序列的最长递增子序列），
//!    把问题切分为若干小段；
//! 3. 小段内部用 Myers O(ND) 贪心算法求解，轨迹受 `MAX_MYERS_D` 限制；
//! 4. Myers 超限时，规模可控则退化为动态规划 LCS 或 bitset LCS；
//! 5. 真正超大规模时使用贪心公共锚点，并由 `diff_lines_with_status` 将结果标记为
//!    `Approximate`。该结果仍可重建右侧内容，但不保证最小编辑距离。
//!
//! `diff_lines` 是保留原有签名的便捷接口，不返回精确性状态；需要区分精确与近似结果时，
//! 请使用 `diff_lines_with_status`。

use std::collections::{HashMap, HashSet};
use std::hash::Hash;

use crate::normalize::{normalize_line, DiffOptions};

/// Myers 轨迹允许的最大编辑距离（超出则退化到其它算法）。
const MAX_MYERS_D: usize = 1500;
/// 动态规划 LCS 允许的最大单元数（超出则尝试其它算法）。
const MAX_DP_CELLS: usize = 4_000_000;
/// bitset LCS 轨迹允许的最大字节数。
const MAX_LCS_STATE_BYTES: usize = 64 * 1024 * 1024;
/// 可以直接使用最优算法（Myers / DP）求解的规模上限（单元数）。
const OPTIMAL_LIMIT: usize = 250_000;

/// 差异类型。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiffKind {
    /// 两侧相同。
    Equal,
    /// 仅右侧存在（新增）。
    Insert,
    /// 仅左侧存在（删除）。
    Delete,
    /// 左侧一行被右侧一行替换。
    Modify,
}

/// 单行差异操作。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DiffOp {
    /// 差异类型。
    pub kind: DiffKind,
    /// 左侧行号（0 起）；右侧新增时为 `None`。
    pub left_line: Option<u32>,
    /// 右侧行号（0 起）；左侧删除时为 `None`。
    pub right_line: Option<u32>,
}

/// 行级差异结果的精确性状态。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiffStatus {
    /// 结果由最优算法或可证明安全的锚点切分得到。
    Exact,
    /// 输入超出精确算法资源上限；结果仍可重建右侧，但不保证最小编辑距离。
    Approximate,
}

/// 带精确性状态的行级差异结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiffResult {
    /// 按顺序排列的差异操作。
    pub ops: Vec<DiffOp>,
    /// 结果是否为精确差异。
    pub status: DiffStatus,
}

/// 内部差异脚本。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Op {
    /// 公共行。
    Keep,
    /// 左侧独有行。
    Del,
    /// 右侧独有行。
    Ins,
}

/// 内部差异脚本及其精确性状态。
pub(crate) struct DiffScript {
    pub(crate) ops: Vec<Op>,
    pub(crate) status: DiffStatus,
}

/// 待处理任务。
enum Task<'a, T> {
    /// 待比较的两段内容。
    Seg(&'a [T], &'a [T]),
    /// 待追加的固定输出。
    Emit(Vec<Op>),
}

/// 计算行级差异。
///
/// 归一化（按 `opts`）仅用于比较，输出的行号始终指向原始输入。
/// 返回的操作按顺序排列，配合左侧内容可以完整重建右侧内容。
///
/// 本函数保留原有便捷签名，但会丢弃精确性状态。对真正超大规模输入，结果可能为
/// [`DiffStatus::Approximate`]；需要检查精确性时请使用 [`diff_lines_with_status`]。
pub fn diff_lines(left: &[&str], right: &[&str], opts: DiffOptions) -> Vec<DiffOp> {
    diff_lines_with_status(left, right, opts).ops
}

/// 计算行级差异，并明确返回结果的精确性状态。
///
/// 归一化（按 `opts`）仅用于比较，输出的行号始终指向原始输入。
/// 返回的操作按顺序排列，配合左侧内容可以完整重建右侧内容。
///
/// 当 Myers、DP 与 bitset LCS 均超出资源上限时，算法会使用贪心公共锚点，并将
/// [`DiffResult::status`] 标记为 [`DiffStatus::Approximate`]。近似结果不保证最小编辑距离，
/// 也不保证所有可对齐的公共行都被保留；调用方不应将其呈现为精确差异。
pub fn diff_lines_with_status(left: &[&str], right: &[&str], opts: DiffOptions) -> DiffResult {
    let left_norm: Vec<String> = left.iter().map(|s| normalize_line(s, opts)).collect();
    let right_norm: Vec<String> = right.iter().map(|s| normalize_line(s, opts)).collect();
    let left_view: Vec<&str> = left_norm.iter().map(|s| s.as_str()).collect();
    let right_view: Vec<&str> = right_norm.iter().map(|s| s.as_str()).collect();
    let script = diff_items_with_status(&left_view, &right_view);
    DiffResult {
        ops: build_ops(&script.ops),
        status: script.status,
    }
}

/// 将差异脚本转换为逐行的差异操作。
fn build_ops(script: &[Op]) -> Vec<DiffOp> {
    let mut ops: Vec<DiffOp> = Vec::with_capacity(script.len());
    let mut left_no = 0u32;
    let mut right_no = 0u32;
    let mut index = 0usize;
    while index < script.len() {
        match script[index] {
            Op::Keep => {
                ops.push(DiffOp {
                    kind: DiffKind::Equal,
                    left_line: Some(left_no),
                    right_line: Some(right_no),
                });
                left_no += 1;
                right_no += 1;
                index += 1;
            }
            _ => {
                // 收集一段连续变更（删除与新增的混合块）。
                let mut deletes: Vec<u32> = Vec::new();
                let mut inserts: Vec<u32> = Vec::new();
                while index < script.len() && script[index] != Op::Keep {
                    match script[index] {
                        Op::Del => {
                            deletes.push(left_no);
                            left_no += 1;
                        }
                        Op::Ins => {
                            inserts.push(right_no);
                            right_no += 1;
                        }
                        Op::Keep => {}
                    }
                    index += 1;
                }
                // 成对出现的删除与新增视为「替换」。
                let pairs = deletes.len().min(inserts.len());
                for (del, ins) in deletes.iter().zip(inserts.iter()).take(pairs) {
                    ops.push(DiffOp {
                        kind: DiffKind::Modify,
                        left_line: Some(*del),
                        right_line: Some(*ins),
                    });
                }
                for &del in &deletes[pairs..] {
                    ops.push(DiffOp {
                        kind: DiffKind::Delete,
                        left_line: Some(del),
                        right_line: None,
                    });
                }
                for &ins in &inserts[pairs..] {
                    ops.push(DiffOp {
                        kind: DiffKind::Insert,
                        left_line: None,
                        right_line: Some(ins),
                    });
                }
            }
        }
    }
    ops
}

/// 通用差异脚本求解（对 `&str` 与 `char` 均可使用）。
pub(crate) fn diff_items<T: Hash + Eq>(a: &[T], b: &[T]) -> Vec<Op> {
    diff_items_with_status(a, b).ops
}

/// 带精确性状态的通用差异脚本求解。
pub(crate) fn diff_items_with_status<T: Hash + Eq>(a: &[T], b: &[T]) -> DiffScript {
    let mut out: Vec<Op> = Vec::new();
    let mut stack: Vec<Task<T>> = vec![Task::Seg(a, b)];
    let mut status = DiffStatus::Exact;
    while let Some(task) = stack.pop() {
        match task {
            Task::Emit(ops) => out.extend(ops),
            Task::Seg(seg_a, seg_b) => {
                // 公共前缀
                let mut prefix = 0usize;
                while prefix < seg_a.len() && prefix < seg_b.len() && seg_a[prefix] == seg_b[prefix]
                {
                    prefix += 1;
                }
                out.extend(std::iter::repeat(Op::Keep).take(prefix));
                let trimmed_a = &seg_a[prefix..];
                let trimmed_b = &seg_b[prefix..];
                // 公共后缀
                let mut suffix = 0usize;
                while suffix < trimmed_a.len()
                    && suffix < trimmed_b.len()
                    && trimmed_a[trimmed_a.len() - 1 - suffix]
                        == trimmed_b[trimmed_b.len() - 1 - suffix]
                {
                    suffix += 1;
                }
                let core_a = &trimmed_a[..trimmed_a.len() - suffix];
                let core_b = &trimmed_b[..trimmed_b.len() - suffix];

                let mut pending: Vec<Task<T>> = Vec::new();
                if core_a.is_empty() {
                    pending.push(Task::Emit(vec![Op::Ins; core_b.len()]));
                } else if core_b.is_empty() {
                    pending.push(Task::Emit(vec![Op::Del; core_a.len()]));
                } else if core_a.len().saturating_mul(core_b.len()) <= OPTIMAL_LIMIT {
                    // 规模可控时直接用 Myers 求最优差异，保证结果最优。
                    pending.push(Task::Emit(optimal_diff(core_a, core_b)));
                } else {
                    let anchors = unique_anchors(core_a, core_b);
                    if anchors.is_empty() {
                        if let Some(ops) = large_diff(core_a, core_b) {
                            pending.push(Task::Emit(ops));
                        } else {
                            let anchors = greedy_anchors(core_a, core_b);
                            if anchors.is_empty() {
                                // 没有公共行时，整段替换是精确结果。
                                pending.push(Task::Emit(replace_diff(core_a, core_b)));
                            } else {
                                // 贪心锚点不保证最优，明确标记为近似结果。
                                status = DiffStatus::Approximate;
                                push_anchor_tasks(&mut pending, core_a, core_b, &anchors);
                            }
                        }
                    } else {
                        push_anchor_tasks(&mut pending, core_a, core_b, &anchors);
                    }
                }
                // 后缀任务先入栈（后处理），核心任务后入栈（先处理）。
                if suffix > 0 {
                    stack.push(Task::Emit(vec![Op::Keep; suffix]));
                }
                for task in pending.into_iter().rev() {
                    stack.push(task);
                }
            }
        }
    }
    DiffScript { ops: out, status }
}

/// 把锚点两侧的子段与锚点本身转换为待处理任务。
fn push_anchor_tasks<'a, T>(
    pending: &mut Vec<Task<'a, T>>,
    a: &'a [T],
    b: &'a [T],
    anchors: &[(usize, usize)],
) {
    let mut ai = 0usize;
    let mut bi = 0usize;
    for &(pos_a, pos_b) in anchors {
        pending.push(Task::Seg(&a[ai..pos_a], &b[bi..pos_b]));
        pending.push(Task::Emit(vec![Op::Keep]));
        ai = pos_a + 1;
        bi = pos_b + 1;
    }
    pending.push(Task::Seg(&a[ai..], &b[bi..]));
}

/// 在两侧唯一出现的公共行上建立锚点。
fn unique_anchors<T: Hash + Eq>(a: &[T], b: &[T]) -> Vec<(usize, usize)> {
    let mut count_a: HashMap<&T, usize> = HashMap::new();
    for item in a {
        *count_a.entry(item).or_insert(0) += 1;
    }
    let mut count_b: HashMap<&T, usize> = HashMap::new();
    for item in b {
        *count_b.entry(item).or_insert(0) += 1;
    }
    let mut pos_b: HashMap<&T, usize> = HashMap::new();
    for (index, item) in b.iter().enumerate() {
        pos_b.entry(item).or_insert(index);
    }
    let mut candidates: Vec<(usize, usize)> = Vec::new();
    for (index, item) in a.iter().enumerate() {
        if count_a.get(item) == Some(&1) && count_b.get(item) == Some(&1) {
            if let Some(&other) = pos_b.get(item) {
                candidates.push((index, other));
            }
        }
    }
    longest_increasing(&candidates)
}

/// 对按左侧位置升序排列的候选，取右侧位置的最长严格递增子序列。
fn longest_increasing(candidates: &[(usize, usize)]) -> Vec<(usize, usize)> {
    let mut tails: Vec<usize> = Vec::new();
    let mut previous: Vec<Option<usize>> = vec![None; candidates.len()];
    for (index, &(_, value)) in candidates.iter().enumerate() {
        let pos = tails.partition_point(|&t| candidates[t].1 < value);
        if pos > 0 {
            previous[index] = Some(tails[pos - 1]);
        }
        if pos == tails.len() {
            tails.push(index);
        } else {
            tails[pos] = index;
        }
    }
    let mut chain: Vec<(usize, usize)> = Vec::new();
    let mut current = tails.last().copied();
    while let Some(index) = current {
        chain.push(candidates[index]);
        current = previous[index];
    }
    chain.reverse();
    chain
}

/// 规模可控时的求解：Myers 优先，失败则退回动态规划（两者都是最优解）。
fn optimal_diff<T: Hash + Eq>(a: &[T], b: &[T]) -> Vec<Op> {
    if let Some(ops) = myers(a, b, MAX_MYERS_D) {
        return ops;
    }
    dp_lcs(a, b)
}

/// 大规模段的精确求解：Myers、DP 与 bitset LCS 依次尝试。
///
/// 返回 `None` 表示输入超出精确算法资源上限，需要由调用方标记为近似结果。
fn large_diff<T: Hash + Eq>(a: &[T], b: &[T]) -> Option<Vec<Op>> {
    if let Some(ops) = myers(a, b, MAX_MYERS_D) {
        return Some(ops);
    }
    if a.len().saturating_mul(b.len()) <= MAX_DP_CELLS {
        return Some(dp_lcs(a, b));
    }
    if !has_common_item(a, b) {
        return Some(replace_diff(a, b));
    }
    bitset_lcs(a, b)
}

/// 判断两侧是否至少存在一个公共元素。
fn has_common_item<T: Hash + Eq>(a: &[T], b: &[T]) -> bool {
    let items: HashSet<&T> = a.iter().collect();
    b.iter().any(|item| items.contains(item))
}

/// 两侧没有公共元素时的精确整段替换。
fn replace_diff<T>(a: &[T], b: &[T]) -> Vec<Op> {
    let mut ops: Vec<Op> = Vec::with_capacity(a.len() + b.len());
    ops.extend(std::iter::repeat(Op::Del).take(a.len()));
    ops.extend(std::iter::repeat(Op::Ins).take(b.len()));
    ops
}

/// 为超大规模输入建立贪心公共子序列锚点。
///
/// 该锚点集合不保证最长，但每个锚点都是可证明的公共行，可避免把整段公共内容
/// 无条件标为修改。调用方必须把最终结果标记为 [`DiffStatus::Approximate`]。
fn greedy_anchors<T: Hash + Eq>(a: &[T], b: &[T]) -> Vec<(usize, usize)> {
    let mut positions: HashMap<&T, Vec<usize>> = HashMap::new();
    for (index, item) in b.iter().enumerate() {
        positions.entry(item).or_default().push(index);
    }

    let mut anchors: Vec<(usize, usize)> = Vec::new();
    let mut next_b = 0usize;
    for (index, item) in a.iter().enumerate() {
        let Some(candidates) = positions.get(item) else {
            continue;
        };
        let candidate = candidates.partition_point(|&position| position < next_b);
        if let Some(&position) = candidates.get(candidate) {
            anchors.push((index, position));
            next_b = position + 1;
        }
    }
    anchors
}

/// 使用 bitset LCS 在中等规模输入上求精确差异。
///
/// 与完整矩阵 DP 相比，bitset 将状态空间压缩到约 `N * M / 64` 位；超出
/// [`MAX_LCS_STATE_BYTES`] 时返回 `None`，由上层进入显式近似路径。
fn bitset_lcs<T: Hash + Eq>(a: &[T], b: &[T]) -> Option<Vec<Op>> {
    let direct_bytes = bitset_state_bytes(a.len(), b.len())?;
    let swapped_bytes = bitset_state_bytes(b.len(), a.len())?;
    let swapped = swapped_bytes < direct_bytes;
    let state_bytes = if swapped { swapped_bytes } else { direct_bytes };
    if state_bytes > MAX_LCS_STATE_BYTES {
        return None;
    }

    let (first, second) = if swapped { (b, a) } else { (a, b) };
    let rows = first.len().checked_add(1)?;
    let words = second.len().checked_add(63)? / 64;
    let mut positions: HashMap<&T, Vec<usize>> = HashMap::new();
    for (index, item) in second.iter().enumerate() {
        positions.entry(item).or_default().push(index);
    }

    let mut states: Vec<Vec<u64>> = Vec::with_capacity(rows);
    let mut row = vec![0u64; words];
    states.push(row.clone());
    for item in first {
        let mut combined = row.clone();
        if let Some(indices) = positions.get(item) {
            for &index in indices {
                combined[index / 64] |= 1u64 << (index % 64);
            }
        }

        // y = (row << 1) | 1，按 64 位字处理进位。
        let mut shifted = vec![0u64; words];
        let mut carry = 1u64;
        for word in 0..words {
            shifted[word] = (row[word] << 1) | carry;
            carry = row[word] >> 63;
        }

        // row = combined & !(combined - shifted)，按 64 位字处理借位。
        let mut borrow = 0u128;
        for word in 0..words {
            let subtrahend = shifted[word] as u128 + borrow;
            let value = combined[word] as u128;
            let difference = value.wrapping_sub(subtrahend) as u64;
            row[word] = combined[word] & !difference;
            borrow = u128::from(value < subtrahend);
        }
        states.push(row.clone());
    }

    let mut ops: Vec<Op> = Vec::with_capacity(first.len() + second.len());
    let mut i = first.len();
    let mut j = second.len();
    while i > 0 && j > 0 {
        if first[i - 1] == second[j - 1] {
            ops.push(Op::Keep);
            i -= 1;
            j -= 1;
        } else if lcs_len_at(&states, i - 1, j) >= lcs_len_at(&states, i, j - 1) {
            ops.push(Op::Del);
            i -= 1;
        } else {
            ops.push(Op::Ins);
            j -= 1;
        }
    }
    while i > 0 {
        ops.push(Op::Del);
        i -= 1;
    }
    while j > 0 {
        ops.push(Op::Ins);
        j -= 1;
    }
    ops.reverse();

    if swapped {
        for op in &mut ops {
            *op = match *op {
                Op::Keep => Op::Keep,
                Op::Del => Op::Ins,
                Op::Ins => Op::Del,
            };
        }
    }
    Some(ops)
}

/// 计算 bitset LCS 状态占用的字节数；溢出时返回 `None`。
fn bitset_state_bytes(rows: usize, columns: usize) -> Option<usize> {
    let words = columns.checked_add(63)? / 64;
    rows.checked_add(1)?
        .checked_mul(words)?
        .checked_mul(std::mem::size_of::<u64>())
}

/// 读取 bitset 状态中前缀 `(i, j)` 的 LCS 长度。
fn lcs_len_at(states: &[Vec<u64>], i: usize, j: usize) -> u32 {
    let row = &states[i];
    let full_words = j / 64;
    let remaining_bits = j % 64;
    let mut length = row[..full_words]
        .iter()
        .map(|word| word.count_ones())
        .sum::<u32>();
    if remaining_bits > 0 {
        let mask = (1u64 << remaining_bits) - 1;
        length += (row[full_words] & mask).count_ones();
    }
    length
}

/// Myers O(ND) 贪心算法；编辑距离超过 `max_d` 时返回 `None`。
fn myers<T: PartialEq>(a: &[T], b: &[T], max_d: usize) -> Option<Vec<Op>> {
    let n = a.len();
    let m = b.len();
    let max = n + m;
    let offset = max as isize + 1;
    let size = 2 * max + 3;
    let mut v: Vec<isize> = vec![-1; size];
    v[(offset + 1) as usize] = 0;
    let mut trace: Vec<Vec<isize>> = Vec::new();

    for d in 0..=max {
        if d > max_d {
            return None;
        }
        let d_isize = d as isize;
        let lo = (offset - d_isize) as usize;
        let hi = (offset + d_isize) as usize;
        trace.push(v[lo..=hi].to_vec());

        let mut k = -d_isize;
        while k <= d_isize {
            let idx_prev = (offset + k - 1) as usize;
            let idx_next = (offset + k + 1) as usize;
            let mut x: isize = if k == -d_isize || (k != d_isize && v[idx_prev] < v[idx_next]) {
                v[idx_next]
            } else {
                v[idx_prev] + 1
            };
            let mut y = x - k;
            while (x as usize) < n && (y as usize) < m && a[x as usize] == b[y as usize] {
                x += 1;
                y += 1;
            }
            v[(offset + k) as usize] = x;
            if (x as usize) >= n && (y as usize) >= m {
                return Some(backtrack(&trace, x, y));
            }
            k += 2;
        }
    }
    None
}

/// Myers 轨迹回溯。
fn backtrack(trace: &[Vec<isize>], end_x: isize, end_y: isize) -> Vec<Op> {
    let mut ops: Vec<Op> = Vec::new();
    let mut x = end_x;
    let mut y = end_y;
    let mut d = trace.len() as isize - 1;
    while d > 0 {
        let row = &trace[d as usize];
        let off = d;
        let k = x - y;
        let prev_k =
            if k == -d || (k != d && row[(k - 1 + off) as usize] < row[(k + 1 + off) as usize]) {
                k + 1
            } else {
                k - 1
            };
        let prev_x = row[(prev_k + off) as usize];
        let prev_y = prev_x - prev_k;
        while x > prev_x && y > prev_y {
            x -= 1;
            y -= 1;
            ops.push(Op::Keep);
        }
        if x == prev_x {
            ops.push(Op::Ins);
        } else {
            ops.push(Op::Del);
        }
        x = prev_x;
        y = prev_y;
        d -= 1;
    }
    while x > 0 && y > 0 {
        x -= 1;
        y -= 1;
        ops.push(Op::Keep);
    }
    ops.reverse();
    ops
}

/// 动态规划求最长公共子序列（规模受限时作为 Myers 的退路）。
fn dp_lcs<T: PartialEq>(a: &[T], b: &[T]) -> Vec<Op> {
    let n = a.len();
    let m = b.len();
    let width = m + 1;
    let mut dp: Vec<u32> = vec![0; (n + 1) * width];
    for i in 1..=n {
        for j in 1..=m {
            let idx = i * width + j;
            dp[idx] = if a[i - 1] == b[j - 1] {
                dp[(i - 1) * width + j - 1] + 1
            } else {
                dp[(i - 1) * width + j].max(dp[i * width + j - 1])
            };
        }
    }
    let mut ops: Vec<Op> = Vec::new();
    let mut i = n;
    let mut j = m;
    while i > 0 && j > 0 {
        if a[i - 1] == b[j - 1] {
            ops.push(Op::Keep);
            i -= 1;
            j -= 1;
        } else if dp[(i - 1) * width + j] >= dp[i * width + j - 1] {
            ops.push(Op::Del);
            i -= 1;
        } else {
            ops.push(Op::Ins);
            j -= 1;
        }
    }
    while i > 0 {
        ops.push(Op::Del);
        i -= 1;
    }
    while j > 0 {
        ops.push(Op::Ins);
        j -= 1;
    }
    ops.reverse();
    ops
}

#[cfg(test)]
mod tests {
    use super::{bitset_lcs, dp_lcs, Op};

    #[test]
    fn bitset_lcs_matches_dp_on_repeated_inputs() {
        let mut seed: u64 = 0x2545_F491_4F6C_DD1D;
        let mut next = move || {
            seed = seed
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (seed >> 33) as usize
        };

        for _ in 0..200 {
            let alphabet = 1 + next() % 4;
            let left: Vec<usize> = (0..next() % 40).map(|_| next() % alphabet).collect();
            let right: Vec<usize> = (0..next() % 40).map(|_| next() % alphabet).collect();
            let dp = dp_lcs(&left, &right);
            let bitset = bitset_lcs(&left, &right).expect("小输入不应超过 bitset 上限");
            assert_eq!(
                bitset.iter().filter(|op| **op == Op::Keep).count(),
                dp.iter().filter(|op| **op == Op::Keep).count(),
                "bitset LCS 不是最优解: {left:?} vs {right:?}"
            );

            let mut rebuilt_left = Vec::new();
            let mut rebuilt_right = Vec::new();
            let mut li = 0usize;
            let mut ri = 0usize;
            for op in bitset {
                match op {
                    Op::Keep => {
                        rebuilt_left.push(left[li]);
                        rebuilt_right.push(right[ri]);
                        li += 1;
                        ri += 1;
                    }
                    Op::Del => {
                        rebuilt_left.push(left[li]);
                        li += 1;
                    }
                    Op::Ins => {
                        rebuilt_right.push(right[ri]);
                        ri += 1;
                    }
                }
            }
            assert_eq!(rebuilt_left, left);
            assert_eq!(rebuilt_right, right);
        }
    }
}
