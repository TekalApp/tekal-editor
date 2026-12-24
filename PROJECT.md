# 项目指南（TekalApp/tekal-editor）

本文件由本仓自由维护，不受 `TekalApp/tekal-gov` 自动覆盖。请在此补充项目架构、目录说明、构建与测试命令、领域约定及对组织治理规则的加严扩展。

组织级治理基线与受管只读边界见 [AGENTS.md](AGENTS.md)（禁止直接修改受管文件）。

---

## 1. 项目定位

Tekal Editor 是一款面向 **Windows / Linux / macOS** 的跨平台高性能文本与数据编辑器。
技术栈为 **Rust 核心引擎 + Flutter 统一界面**，三系统共用同一套界面代码。

产品差异化支点（按优先级）：

1. **大文件处理** — 内存占用与打开速度是首要承诺，见 [docs/03-design/performance.md](docs/03-design/performance.md)
2. **表格数据编辑** — CSV/TSV/DSV 的表格化编辑与数据分析
3. **搜索替换深度** — 字面 / 转义 / 正则 / 数字范围 / 模糊 五种匹配模式
4. **跨平台一致性** — 三系统同一套 UI、同一套行为，仅平台原生交互有差异

> **命名约束（硬性）**：本仓全部文档、代码、注释、提交信息中不得出现任何第三方商业产品名称。
> 对标产品统一以「对标编辑器」指代。提交前须通过 `bash scripts/check-naming.sh` 检查（脚本内置被禁词，源码中不出现连续字面量）。

## 2. 目录结构

```
tekal-editor/
├── crates/                  Rust 核心（纯逻辑，不含 GUI）
│   ├── tekal-core/          文本模型：缓冲区 / 行索引 / 选区 / 撤消
│   ├── tekal-encoding/      编码检测与编解码转换
│   ├── tekal-search/        搜索引擎（5 种匹配模式）
│   ├── tekal-data/          CSV / 排序 / 去重 / 统计
│   ├── tekal-diff/          行级与字符级差异
│   ├── tekal-highlight/     语法高亮与折叠区间
│   ├── tekal-ffi/           C ABI 边界（唯一允许 unsafe 的 crate）
│   └── tekal-script/        脚本/插件设计；运行时延后至 M6（暂不加入 workspace）
├── app/                     Flutter 外壳（Windows/Linux/macOS 同一套）
├── docs/                    调研 / 需求 / 设计 / 里程碑
├── scripts/                 构建、打包、基准测试脚本
├── Cargo.toml               Rust workspace
└── PROJECT.md               本文件
```

> `tekal-script` 的 Lua/WASM 运行时不属于 Issue #3 的 M0/M1 范围，本 Issue 仅交付脚本/插件设计文档。目录与 `Cargo.toml` 保留，但不列入 Cargo workspace；待 M6 独立 Issue 明确运行时范围并开始实现，且补齐 `src/lib.rs` 与对应测试后，再恢复 workspace member 和依赖声明。

各 crate 与 Flutter 侧模块的**公开 API 契约**见
[docs/03-design/crate-contracts.md](docs/03-design/crate-contracts.md)。修改契约需按该文第 10 节流程处理。

## 3. 构建与测试命令

### 3.1 环境要求

| 工具 | 版本 | 说明 |
| --- | --- | --- |
| Rust | ≥ 1.80（当前 1.99.1） | edition 2021 |
| Flutter | ≥ 3.50 stable | 当前 3.50.3，Dart 3.14.3 |
| CMake / Clang | 任意近期版本 | 仅 Flutter Linux 桌面构建需要 |

Flutter SDK 默认路径：`$HOME/development/flutter`（当前机器为 `/home/yangsen/development/flutter`）。可通过 `FLUTTER_ROOT` 或 `FLUTTER_BIN` 覆盖；`scripts/smoke.sh` 会打印并检查实际使用的 `flutter` 路径。

### 3.2 Rust 侧

```bash
# 全量构建与测试
cargo build --workspace
cargo test --workspace

# 单 crate 迭代（日常开发推荐）
cargo build -p tekal-core
cargo test  -p tekal-core

# 质量门禁（提交前必跑）
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all -- --check

# 基准
cargo bench -p tekal-core
```

### 3.3 Flutter 侧

```bash
export PATH="$HOME/development/flutter/bin:$PATH"

# 依赖
cd app && flutter pub get

# 静态检查与测试
cd app && flutter analyze
cd app && flutter test

# Linux 构建（当前主力平台）
cd app && flutter build linux --release

# Windows 构建（在 Windows 主机上）
cd app && flutter build windows --release

# macOS 构建（在 macOS 主机上）
cd app && flutter build macos --release
```

### 3.4 文档与基准脚本

```bash
bash scripts/smoke.sh          # 构建 + 测试 + 冒烟
bash scripts/bench.sh          # 生成语料并跑基准
```

## 4. 代码规范

### 4.1 Rust 侧

| 规则 | 说明 |
| --- | --- |
| 禁止 `unsafe` | 仅 `tekal-ffi` 允许，且必须用 `// SAFETY:` 注释说明不变量 |
| 公开函数不得 panic | 全部可失败路径返回 `Result<T, TekalError>` |
| 错误类型唯一 | 引擎层统一 `tekal_core::error::TekalError`，禁止自定义错误枚举散落各 crate |
| 禁止全局可变状态 | 引擎层无全局单例；FFI 层的句柄表是唯一例外，且必须 `Mutex` 保护 |
| 复杂度标注 | 对 O(N·D) 或更差的算法，在 doc comment 中写明复杂度 |
| 注释语言 | 注释与 doc comment 使用中文；标识符使用英文 |
| 格式化 | `cargo fmt` 为准，不手工调整格式 |

### 4.2 Dart 侧

| 规则 | 说明 |
| --- | --- |
| 文本语义只在 Rust | Dart 侧不得实现行拆分、编码转换、匹配、编辑原语 |
| 不持有全文 | 除小文件外，Dart 不得持有整个文档的 `String` |
| 平台分支集中 | `Platform.isXxx` 只允许出现在 `app/lib/core/platform/` 下 |
| 状态单向流动 | Rust 事件 → Dart 状态 → UI；UI 事件 → 命令 → Rust，不反向直写 |
| 禁用 `print` | 使用结构化日志，按级别过滤 |

### 4.3 通用

- 提交信息遵循 Conventional Commits（见组织治理基线）。
- 每个 PR 关联一个主 Issue。
- PR 描述须区分「已验证」与「未验证」项。

## 5. 领域约定

### 5.1 命令注册表

所有用户可触发的功能都必须注册为一条命令，ID 形如 `<域>.<动作>`（如 `file.save`、`search.findNext`）。
菜单、工具栏、右键菜单、命令面板、快捷键**全部由注册表派生**，不得在 UI 代码中硬编码功能入口。

命令元数据至少包含：ID、显示名、分类、默认快捷键（按平台）、启用条件（谓词）、执行器。

### 5.2 快捷键

- 语义动作与按键组合分离：代码中只引用语义动作，**禁止硬编码 `Ctrl+S` 一类判断**。
- 三平台绑定表独立存储（见 [docs/03-design/shortcuts.md](docs/03-design/shortcuts.md)）。
- 快捷键速查表由绑定表在运行时生成，不维护第二份手写清单。

### 5.3 位置与坐标

| 概念 | 定义 | 用途 |
| --- | --- | --- |
| `Offset` | 字节偏移 | 引擎内部一切定位 |
| `Position` | 行号 + UTF-16 码元列号 | UI 展示与用户输入 |
| `LineNo` | 0 起始行号 | 行索引 |

换算统一由 `tekal_core::line_index::LineIndex` 负责，其他模块不得自行实现行列换算。

### 5.4 编码与换行

- 文档内部统一以**字节**存储，以 **UTF-16 列号**对外暴露。
- 换行符在内存中是逻辑概念；保存时才按 `Eol` 落盘。
- 编码检测结果带置信度，UI 必须能展示候选并允许用户改选。

### 5.5 编码标识与换行枚举的归属

`Encoding` 与 `Eol` 枚举定义在 `tekal-core`，使 `Document` 无需依赖 `tekal-encoding`；
实际编解码实现位于 `tekal-encoding`。新增编码时两处同步修改。

### 5.6 配置档

配置档按文件扩展名 / 文件名 / 内容特征匹配，命中后覆盖编辑器设置。
配置档的优先级：**文件专属 > 扩展名匹配 > 兜底默认**。

### 5.7 大文件

| 阈值 | 模式 |
| --- | --- |
| < 8 MB | 全量载入 + 全量行索引，可编辑 |
| 8 MB – 64 MB | 全量载入 + 惰性行索引，可编辑 |
| > 64 MB | mmap 只读 + 稀疏检查点 + 虚拟滚动 |

阈值可在设置中调整。大文件模式下编辑被拒绝，并提供「转为可编辑副本」入口。

### 5.8 文档标识

- 仓库与产品名：`Tekal Editor` / `tekal-editor`
- Rust crate 前缀：`tekal-`
- Dart 包名：`tekal_editor`
- 命令 ID 分域：`file` `edit` `search` `view` `convert` `insert` `bookmark` `csv` `window` `tools` `macro` `plugin` `help`（与需求矩阵模块前缀对齐）

## 6. 本仓加严规则

以下规则**加严**组织治理基线：

1. **契约先行**：跨 crate 改动前必须先更新 `docs/03-design/crate-contracts.md`，并由执行者与集成者双向确认。
2. **并行写入隔离**：多个执行者并行工作时，文件所有权必须互斥；共享文件（`Cargo.toml`、`lib.rs`、契约文档）由集成者预先固定或串行修改。
3. **验证优先于声明**：任何「已完成」结论必须有实际执行的命令与真实输出为证；未执行的项一律标记「未验证」。
4. **语言约束**：交付前必须执行 `bash scripts/check-naming.sh` 且退出码为 0。
5. **性能门禁**：涉及缓冲区、行索引、搜索、CSV 的改动，必须附带 `cargo bench` 对比数据或明确说明不适用。
6. **里程碑不可膨胀**：新增需求必须先在需求矩阵中登记并评估，未登记的功能不得进入开发。

## 7. 文档索引

| 文档 | 内容 |
| --- | --- |
| [docs/README.md](docs/README.md) | 文档总索引与术语表 |
| [docs/01-research/feature-inventory.md](docs/01-research/feature-inventory.md) | 调研报告：对标产品功能全集（17 分类 / 758 命令） |
| [docs/01-research/ui-teardown.md](docs/01-research/ui-teardown.md) | 调研报告：菜单栏 / 工具栏 / 主界面 / 右键菜单拆解 |
| [docs/02-requirements/feature-matrix.md](docs/02-requirements/feature-matrix.md) | 需求功能清单矩阵（240 项） |
| [docs/02-requirements/feature-specs.md](docs/02-requirements/feature-specs.md) | 逐项需求描述与验收标准 |
| [docs/02-requirements/evaluation.md](docs/02-requirements/evaluation.md) | 逐项评估与裁剪/延后清单 |
| [docs/03-design/architecture.md](docs/03-design/architecture.md) | 总体架构与分层铁律 |
| [docs/03-design/crate-contracts.md](docs/03-design/crate-contracts.md) | crate 公开 API 契约（集成关键路径） |
| [docs/03-design/ui-design.md](docs/03-design/ui-design.md) | 全新 UI 方案 |
| [docs/03-design/shortcuts.md](docs/03-design/shortcuts.md) | 三系统快捷键映射规范 |
| [docs/03-design/scripting.md](docs/03-design/scripting.md) | 宏与插件新体系（Lua + WASM） |
| [docs/03-design/performance.md](docs/03-design/performance.md) | 内存占用与读写优化设计 |
| [docs/03-design/replication-process.md](docs/03-design/replication-process.md) | 复刻流程与规范 |
| [docs/04-milestones/roadmap.md](docs/04-milestones/roadmap.md) | 里程碑规划 |

## 8. 当前状态

| 里程碑 | 状态 | 说明 |
| --- | --- | --- |
| M0 调研与需求基线 | ✅ 完成 | 调研报告、240 项矩阵、逐项规格、逐项评估 |
| M0 架构与契约 | ✅ 完成 | 架构文档、UI 方案、快捷键规范、crate 契约 |
| M1 核心引擎 | 🔄 进行中 | tekal-core / encoding / search / data / diff / highlight |
| M2 界面外壳 | ⏳ 未开始 | Flutter 标签页 / 菜单 / 工具栏 / 状态栏 |
| M3–M8 | ⏳ 未开始 | 见里程碑文档 |

进行中的工作跟踪于 Issue #3（`feat/m0-m1-foundation` 分支）。