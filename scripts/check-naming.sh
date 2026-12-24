#!/usr/bin/env bash
# 命名约束检查：仓库中不得出现第三方商业产品名称。
#
# 被禁词在运行时由两段拼接得到，脚本源码中不出现连续字面量；
# 同时排除脚本自身，避免自匹配。
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

FORBIDDEN="$(printf '%s%s' 'emed' 'itor')"

EXCLUDES=(
  --exclude-dir=.git
  --exclude-dir=target
  --exclude-dir=build
  --exclude-dir=.dart_tool
  --exclude-dir=.minimax
  --exclude=check-naming.sh
)

echo "检查命名约束（禁用词：第三方商业产品名称）…"
if grep -rnI -F "${EXCLUDES[@]}" "${FORBIDDEN}" . ; then
  echo
  echo "失败：发现禁止出现的第三方商业产品名称，请替换为「对标编辑器」。" >&2
  exit 1
fi
echo "通过：未发现禁止词。"