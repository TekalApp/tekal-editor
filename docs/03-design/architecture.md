# 总体架构

## 1. 分层原则

```
┌──────────────────────────────────────────────────────┐
│  app/  Flutter 外壳（Windows / Linux / macOS 同一套）  │
│  · 渲染、交互、窗口、面板、主题                       │
│  · 只做「呈现」与「输入采集」，不含任何文本语义         │
├──────────────────────────────────────────────────────┤
│  crates/tekal-ffi  C ABI 边界                        │
│  · 句柄表、错误码、事件回调、内存所有权约定             │
├──────────────────────────────────────────────────────┤
│  crates/tekal-core … （纯 Rust，无 GUI 依赖）          │
│  · 文本模型 / 编码 / 搜索 / 表格 / 差异 / 高亮 / 脚本    │
└──────────────────────────────────────────────────────┘
```

**铁律**（违反即视为缺陷）：

1. **文本语义只在 Rust**。Dart 侧不得实现任何编辑原语、行拆分、编码转换、匹配逻辑。
   Dart 只持有「不透明句柄 + 渲染所需的行片段」。
2. **Dart 不持有全文**。除小文件外，Dart 永远不持有整个文档的 `String`；
   渲染按可见窗口向 Rust 拉取行片段。
3. **平台差异只在适配层**。`platform/` 目录之外不得出现 `Platform.isWindows` 之类的分支。
4. **核心可脱离 UI 运行**。`tekal-core` 的全部类型可在无 GUI 环境下单测，
   这是保证跨平台一致性与可测性的前提。

## 2. 目录结构

```
tekal-editor/
├── crates/
│   ├── tekal-core/        文本模型：文档、缓冲区、行索引、撤销、选区
│   │   └── src/
│   │       ├── buffer.rs      分段缓冲区（piece table）
│   │       ├── document.rs    文档：缓冲区 + 行索引 + 编码 + 撤销栈
│   │       ├── line_index.rs  行起始偏移 + 稀疏检查点
│   │       ├── selection.rs   选区 / 多选区 / 矩形选区
│   │       ├── undo.rs        撤消栈（命令 + 快照）
│   │       └── position.rs    位置（偏移/行列）与换算
│   ├── tekal-encoding/    编码检测、编解码转换、BOM 处理
│   ├── tekal-search/      搜索引擎：字面 / 转义 / 正则 / 数字范围 / 模糊
│   ├── tekal-data/        CSV 解析与操作、排序、去重、统计
│   ├── tekal-diff/        行级/字符级差异、归一化忽略选项
│   ├── tekal-highlight/   语法高亮（增量）、折叠区间、大纲符号
│   ├── tekal-script/      Lua 宿主 + WASM 插件运行时 + 能力授权
│   └── tekal-ffi/         对 Dart 暴露的唯一 crate（C ABI）
├── app/                   Flutter 外壳
│   ├── lib/
│   │   ├── main.dart
│   │   ├── core/            FFI 绑定、句柄封装、错误映射
│   │   ├── model/           不可变视图模型（由 FFI 数据构造）
│   │   ├── ui/              菜单栏、标签页、面板、状态栏、对话框
│   │   ├── editor/          文本渲染（虚拟滚动）、输入处理、IME
│   │   └── theme/           令牌化主题
│   ├── linux/ macos/ windows/   平台工程文件
│   └── test/                Dart 侧集成测试
├── docs/                   本目录（需求与设计文档）
├── scripts/                构建、打包、基准测试脚本
├── Cargo.toml              workspace 根
└── PROJECT.md              本仓工程规范
```

## 3. 核心数据模型

### 3.1 缓冲区：分段表（Piece Table）

```
Document
 ├─ Buffer
 │   ├─ original: Arc<Bytes>      原始文件字节（mmap 或 Vec<u8>）
 │   ├─ add_buffer: Arc<Bytes>    编辑产生的追加字节
 │   └─ pieces: Vec<Piece>        分段描述（来源 + 偏移 + 长度）
 ├─ LineIndex                  行起始偏移 + 稀疏检查点
 ├─ Encoding / Eol
 └─ UndoStack
```

- **为什么用分段表而不是纯 `String`**：编辑时不必搬移整个文档；
  内存占用只与「原始内容 + 增量内容 + 分段描述」相关，与文档总量弱相关。
- **分段描述开销**：每段 24 字节。行数极多时分段数会增长，
  因此提供**分段合并（coalesce）**与**重整（repack）**策略：段数超阈值时合并相邻同源段。
- **大文件模式**：原始内容为 mmap 映射，`original` 本身不占 RSS。

### 3.2 行索引

```
LineIndex
 ├─ checkpoints: Vec<u64>    每 CHECKPOINT_INTERVAL(=1024) 行一个字节偏移
 └─ line_starts: ...         小文件时全量；大文件时按需扫描并缓存
```

- **小文件**（< 阈值）：全量行偏移数组，`O(1)` 行列 ↔ 偏移换算。
- **大文件**：稀疏检查点。行 → 偏移：从最近检查点向前线性扫描（上限 1024 行）。
  偏移 → 行：二分检查点 + 局部扫描。
- **增量维护**：编辑后只更新受影响区间内的检查点，不全量重建。

### 3.3 撤消模型

**决策：命令级撤消 + 区间快照兜底。**

| 变更类型 | 撤消记录 | 说明 |
| --- | --- | --- |
| 插入 | (位置, 删除长度=0, 插入文本) | 直接可逆 |
| 删除 | (位置, 删除文本, 长度) | 保存被删内容 |
| 替换 | 拆为删除 + 插入 | — |
| 连续输入 | 合并为一条（时间窗 + 位置连续） | 避免撤消栈爆炸 |
| 大批量操作 | 记录前后快照引用（Arc） | 避免复制大段文本 |

- 快照使用 `Arc<[u8]>` 共享，避免重复拷贝。
- **撤消栈上限**（默认 200 步或 64MB 预算），超限丢弃最旧并提示。
  这直接服务于「优化内存占用」要求。

### 3.4 位置模型

```
Position { line: u32, column: u32 }   // 面向 UI 与用户
Offset(u64)                            // 面向引擎
```

- UI 层使用行列（便于直接显示与输入），引擎内部使用字节偏移。
- 换算由 `LineIndex` 提供，UTF-16 列号与字节列号的差异在 `position.rs` 内统一处理。

## 4. FFI 边界设计

### 4.1 为什么用 C ABI 而不是自动代码生成

手写 C ABI 的原因：桥接层是**最容易被忽略但最难重构**的部分。
显式手写带来三个好处：句柄与内存所有权清晰可审计；
构建链路简单（Flutter 侧只需 `dart:ffi`，无额外 codegen 步骤）；
出错时定位边界明确。

### 4.2 句柄模型

```rust
// 所有跨边界对象都是不透明句柄
pub struct DocHandle(u64);      // 文档
pub struct SearchHandle(u64);   // 搜索会话
pub struct BufferHandle(u64);   // 可共享的文本缓冲
```

- 句柄由 FFI 层内部的全局表管理，表项为 `Arc<T>`。
- 释放由显式 `*_free(handle)` 调用；文档关闭时 Rust 侧自动释放关联资源。
- 句柄值带类型标签与代数号（generation），避免「释放后复用」的悬垂引用。

### 4.3 错误码

```rust
#[repr(i32)]
pub enum TekalError {
    Ok = 0,
    InvalidHandle = 1,
    InvalidRange = 2,
    EncodingUnsupported = 3,
    RegexInvalid = 4,
    IoFailure = 5,
    PermissionDenied = 6,
    NotFound = 7,
    Cancelled = 8,
    OutOfMemory = 9,
    Unsupported = 10,
}
```

- 错误统一转为 `(code, message)` 返回，**不跨边界 panic**。
- FFI 边界用 `catch_unwind` 兜底，任何 panic 转换为 `Internal` 错误而不是崩溃进程。

### 4.4 事件回调

Rust → Dart 采用**回调 + 事件队列**模型：

```rust
pub type EventCallback = extern "C" fn(user_data: *mut c_void, event: *const TekalEvent);
```

事件类型：文档变更（脏状态、行范围、增量编辑）、
后台任务进度（搜索、索引、批量替换）、
错误与通知、选择区变化、模式变化（文本/CSV）。

- **事件在 Rust 侧入队，由 Dart 侧在帧边界统一拉取**（`poll_events`），
  避免在 Rust 线程直接回调 Dart 造成的线程安全问题与重入。

### 4.5 Linux 动态库构建与加载

- `app/linux/CMakeLists.txt` 定义 `tekal_ffi_build` target，调用
  `cargo build -p tekal-ffi --release`，并固定输出到 workspace 的
  `target/release/libtekal_ffi.so`。Cargo 清单、锁文件和 Rust 源文件是该 target
  的依赖，源码变化会触发重新构建。
- CMake 安装阶段把该动态库复制到 Flutter bundle 的 `lib/`。`flutter build linux`
  通过 Ninja 的 `install` 目标先构建 `all`，因此干净环境也会先生成动态库再打包。
- Dart 动态库加载顺序为：显式路径、`TEKAL_FFI_PATH`、bundle 可执行文件同级的
  `lib/libtekal_ffi.so`、可执行文件同级目录、开发环境 `build/` 与 workspace
  `target/debug/` 候选路径。发布包优先使用随包分发的 release 库。
- M1 的编码检测与解码在 Rust 内完成，但 FFI 尚不返回检测元数据。检测编码、
  置信度、BOM 状态和候选结果接口留到 M2 补齐，不在 M1 扩展 C ABI。

## 5. 线程模型

```
Dart UI 线程（单线程模型）
   │  poll_events / invoke
   ▼
Rust 调度线程（Tokio 多线程运行时）
   ├─ 搜索任务池      rayon/Tokio：文件级并行 + 文件内分块
   ├─ 索引任务        后台构建行索引与高亮
   └─ IO 任务         文件读写、编码转换
```

- **文本编辑本身始终在 UI 线程的同步调用中完成**（保证顺序一致与可预测），
  重操作（跨文件搜索、大索引）放后台。
- 后台搜索产生结果后通过事件队列回传，UI 只应用「不与用户编辑冲突」的区间；
  冲突时丢弃旧结果并用最新查询重新搜索（带版本号丢弃机制）。
- **不引入 GUI 框架到 Rust 侧**：Rust 侧无 GTK/Qt/Win32 依赖；Flutter Linux
  通过 C ABI 加载 `libtekal_ffi.so`，GUI 仍由 Flutter 承担。

## 6. 大文件策略（架构级）

| 阈值 | 策略 |
| --- | --- |
| < 8 MB | 全量载入 `Vec<u8>` + 全量行索引，可自由编辑 |
| 8 MB – 64 MB | 全量载入 + 惰性行索引 |
| > 64 MB | mmap 只读 + 稀疏检查点 + 虚拟滚动；编辑需「另存为」或「解锁编辑」（转存到内存，需确认） |

- 阈值可在设置中调整。
- 大文件模式下，编辑操作被拒绝并给出明确提示与「转为可编辑副本」入口。
  这比「透明地吃掉几十 GB 内存」更符合「优化内存占用」的要求。

## 7. 依赖策略

| 类别 | 选型 | 理由 |
| --- | --- | --- |
| 异步运行时 | `tokio`（仅 IO 与后台任务） | 生态成熟；纯文本处理不依赖它 |
| 并行 | `rayon`（纯计算） | 与 Tokio 解耦，搜索/排序场景更简单 |
| 正则 | `regex` | 无回溯，线性时间，无 DoS 风险；需向用户说明语义差异 |
| 编码 | `encoding_rs` + 自研检测 | 检测需自研（encoding_rs 不含检测） |
| Unicode | `unicode-normalization`、`unicode-segmentation` | 规范化与词边界 |
| 模糊匹配 | 自研（分词 + 编辑距离） | 避免引入重依赖 |
| 脚本 | `mlua`（Lua 5.4） | 纯 Rust 绑定，无系统依赖 |
| 插件 | `wasmtime` | 沙箱与可移植性 |
| 序列化 | `serde` + `serde_json` | 配置与会话 |
| CSV | 自研流式解析器 | 需完全控制增量解析与列索引策略 |

## 8. 测试策略

| 层级 | 位置 | 覆盖 |
| --- | --- | --- |
| Rust 单元测试 | `crates/*/src/**` 内联 | 缓冲区、行索引、编码、搜索、CSV、差异 |
| Rust 集成测试 | `crates/*/tests/` | 端到端引擎行为（打开→编辑→保存→重开） |
| Rust 属性测试 | `crates/tekal-core/tests/` | 撤消/重做不变量、缓冲区一致性 |
| 基准测试 | `crates/*/benches/`（M8 建立） | 打开/搜索/替换/排序/渲染 |
| Dart 集成测试 | `app/test/` | FFI 绑定、状态流转、关键交互 |
| 端到端冒烟 | `scripts/smoke.sh` | 三平台构建 + 启动 + 基本操作 |

`scripts/bench.sh` 先用 `cargo metadata` 检查 workspace 是否声明 `bench` 目标。
没有目标时输出“未配置 bench”并非零退出，避免 `cargo bench` 退化为 lib 单元测试
空跑后返回成功；M8 建立基准目标后，该脚本才作为正常性能回归门禁运行。

**不变量（必须由属性测试守护）**：

1. `undo(redo(op)) == op` 对任意编辑成立。
2. 缓冲区字节序列长度守恒：编辑前后 `len` 差值等于插入-删除。
3. 行索引与缓冲区内容始终一致（随机编辑后校验行数与行首内容）。
4. 编码转换无损：解码→编码→解码结果相同（对可表示字符）。
