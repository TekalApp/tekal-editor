# scripts

本目录存放构建、冒烟与基准脚本。

| 脚本 | 用途 |
| --- | --- |
| `smoke.sh` | 提交前快速门禁：Rust 构建/测试/clippy/fmt + 命名约束检查 + Flutter analyze/test/build |
| `gen_bench_corpus.sh` | 生成**确定性**基准语料（固定随机种子），保证基准结果跨时间可比 |
| `bench.sh` | 生成语料并执行 `cargo bench --workspace` |

环境变量：

| 变量 | 默认 | 说明 |
| --- | --- | --- |
| `FLUTTER_BIN` | `$HOME/development/flutter/bin` | Flutter SDK 的 bin 目录 |
| `CORPUS` | `/tmp/tekal-bench-corpus` | 语料输出目录 |
| `SEED` | `20260101` | 语料随机种子 |
| `BENCH_LARGE` | `0` | 置 `1` 时额外生成 256 MiB 大文件 |

> 语料生成必须保持确定性：任何种子变化都会让历史基准数据失效。
> 调整语料结构时，请同时更新 [performance.md](../docs/03-design/performance.md) 中的基准说明。
