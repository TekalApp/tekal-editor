#!/usr/bin/env bash
# 基准运行：生成语料并执行 Rust 基准测试。
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

step() { printf '\n\033[1;36m==> %s\033[0m\n' "$1"; }
fail() { printf '\n\033[1;31mFAILED: %s\033[0m\n' "$1" >&2; exit 1; }

# `cargo bench` 在没有 bench 目标时会退化为运行 lib 单元测试并返回成功。
# 先检查 workspace 元数据，避免把“没有基准”误报为基准通过。
if ! metadata="$(cargo metadata --no-deps --format-version 1)"; then
  fail "无法读取 Cargo workspace 元数据"
fi
if ! grep -Eq '"kind"[[:space:]]*:[[:space:]]*\[[^]]*"bench"' <<<"$metadata"; then
  fail "未配置 bench 目标；拒绝将 lib 单元测试的空跑当作基准结果"
fi

CORPUS="${CORPUS:-/tmp/tekal-bench-corpus}"

step "生成基准语料"
bash scripts/gen_bench_corpus.sh "$CORPUS"

step "cargo bench --workspace"
cargo bench --workspace -- --output-format bencher 2>/dev/null || cargo bench --workspace

printf '\n\033[1;32m==> bench done（语料: %s）\033[0m\n' "$CORPUS"
