#!/usr/bin/env bash
# 生成确定性基准语料。
# 同一随机种子必然产出完全相同的文件，使基准结果在时间维度上可比较。
set -euo pipefail

OUT="${1:-/tmp/tekal-bench-corpus}"
SEED="${SEED:-20260101}"
mkdir -p "$OUT"

python3 - "$OUT" "$SEED" <<'PY'
import os, random, sys

out, seed = sys.argv[1], int(sys.argv[2])
rng = random.Random(seed)

def write(name, data):
    p = os.path.join(out, name)
    with open(p, "wb") as f:
        f.write(data)
    print(f"{name}: {len(data)/1024/1024:.2f} MiB")

# 1 MiB 纯文本
lines = []
while sum(len(l) + 1 for l in lines) < 1024 * 1024:
    lines.append(f"{rng.randrange(10**8):08d} sample log line with payload {rng.random():.6f}")
write("small_1m.txt", ("\n".join(lines) + "\n").encode())

# 16 MiB 文本
lines = []
while sum(len(l) + 1 for l in lines) < 16 * 1024 * 1024:
    lines.append(f"{rng.randrange(10**12):012d} medium record {rng.random():.8f} {rng.choice(['INFO','WARN','ERROR'])}")
write("medium_16m.txt", ("\n".join(lines) + "\n").encode())

# 256 MiB 文本（用于大文件路径，体积较大，按需生成）
if os.environ.get("BENCH_LARGE", "0") == "1":
    chunk = []
    target = 256 * 1024 * 1024
    written = 0
    with open(os.path.join(out, "large_256m.txt"), "wb") as f:
        while written < target:
            chunk = [f"{rng.randrange(10**12):012d} large record {rng.random():.8f}" for _ in range(20000)]
            data = ("\n".join(chunk) + "\n").encode()
            f.write(data)
            written += len(data)
    print(f"large_256m.txt: {written/1024/1024:.2f} MiB")

# 32 MiB CSV
rows = ["id,name,email,amount,ts"]
buf = []
size = 0
while size < 32 * 1024 * 1024:
    row = f'{rng.randrange(10**9)},name{rng.randrange(10**6)},user{rng.randrange(10**6)}@example.com,{rng.random()*10000:.2f},{rng.randrange(10**9)}'
    buf.append(row)
    size += len(row) + 1
    if len(buf) >= 50000:
        rows.append("\n".join(buf)); buf = []
if buf:
    rows.append("\n".join(buf))
write("medium_32m.csv", ("\n".join(rows) + "\n").encode())

# 含嵌入换行与引号的 CSV
special = [
    '1,"multi\nline, value",ok',
    '2,"quote ""inside""",ok',
    '3,plain,ok',
]
write("special.csv", ("\n".join(special) + "\n").encode())
PY

echo
echo "语料目录: $OUT"
ls -la "$OUT"
