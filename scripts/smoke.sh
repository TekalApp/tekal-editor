#!/usr/bin/env bash
# 冒烟检查：Rust 全量构建与测试 + Flutter 静态检查与构建。
# 用途：提交前与 CI 的快速回归门禁。
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

FLUTTER_ROOT="${FLUTTER_ROOT:-$HOME/development/flutter}"
FLUTTER_BIN="${FLUTTER_BIN:-$FLUTTER_ROOT/bin}"
FLUTTER="$FLUTTER_BIN/flutter"

step() { printf '\n\033[1;36m==> %s\033[0m\n' "$1"; }
fail() { printf '\n\033[1;31mFAILED: %s\033[0m\n' "$1" >&2; exit 1; }

step "Flutter SDK: $FLUTTER"
[ -d "$ROOT/app" ] || fail "缺少 app/，Flutter 外壳尚未建立"
[ -x "$FLUTTER" ] || fail "未找到可执行的 Flutter：$FLUTTER（请设置 FLUTTER_ROOT 或 FLUTTER_BIN）"

step "Rust: build --workspace"
cargo build --workspace --all-targets || fail "cargo build"

step "Rust: test --workspace"
cargo test --workspace || fail "cargo test"

step "Rust: clippy"
cargo clippy --workspace --all-targets -- -D warnings || fail "cargo clippy"

step "Rust: fmt --check"
cargo fmt --all -- --check || fail "cargo fmt"

step "命名约束检查（不得出现第三方商业产品名称）"
bash scripts/check-naming.sh || fail "命名约束检查未通过"

step "Flutter: analyze"
(cd app && PATH="$FLUTTER_BIN:$PATH" "$FLUTTER" analyze) || fail "flutter analyze"

step "Flutter: test"
(cd app && PATH="$FLUTTER_BIN:$PATH" "$FLUTTER" test) || fail "flutter test"

step "Flutter: build linux"
(cd app && PATH="$FLUTTER_BIN:$PATH" "$FLUTTER" build linux --release) || fail "flutter build linux"

printf '\n\033[1;32m==> smoke OK\033[0m\n'
