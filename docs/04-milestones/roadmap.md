# 里程碑路线图

> 本文把 240 项需求和设计文档排入 M0–M8。Issue #3 只覆盖 M0 文档基线、M1 核心引擎及最小工程验证，不提前完成 M2–M8。
> 需求依据见 [feature-matrix.md](../02-requirements/feature-matrix.md) 与 [evaluation.md](../02-requirements/evaluation.md)。

## 1. 里程碑总览

| 里程碑 | 目标 | 主要交付 | 依赖 |
| --- | --- | --- | --- |
| M0 | 调研、需求与设计基线 | 调研报告、240 项矩阵/规格/评估、架构、UI、快捷键、脚本/插件、性能、复刻流程 | 无 |
| M1 | 核心引擎与最小垂直切片 | 分段缓冲区、行索引、选区、撤消、编码、搜索、CSV、差异、高亮；FFI 文档垂直切片；Flutter Linux 骨架 | M0 |
| M2 | 完整界面外壳 | 标签页、菜单、工具栏、面板、状态栏、设置、命令注册表与快捷键投影 | M1 |
| M3 | 查找替换与多选区 | 五种匹配模式、增量查找、跨文件查找替换、多光标、筛选、片段 | M2 |
| M4 | 语法、大文件与差异 | 语法高亮、折叠、大纲、迷你地图、mmap、虚拟滚动、流式保存、文档比较 | M1/M2 |
| M5 | 表格数据 | CSV/TSV/DSV、列操作、排序、筛选、去重、统计、大 CSV 增量处理 | M2/M4 |
| M6 | 扩展与自动化 | Lua、宏录制、WASM 插件、外部工具、配置导入导出；AI 另行评估 | M2/M5 |
| M7 | 三平台交付 | Windows/macOS 构建、打包、签名、文件关联、通知、DPI 与原生集成 | M2–M6 |
| M8 | 性能硬化 | 全场景基准、内存治理、并发调优、回归门禁、启动与保存优化 | M3–M7 |

## 2. M0：需求与设计基线

### 交付物

| 类别 | 文档 | 完成标准 |
| --- | --- | --- |
| 调研 | [feature-inventory.md](../01-research/feature-inventory.md) | 17 分类、758 条来源命令有取舍说明 |
| 调研 | [ui-teardown.md](../01-research/ui-teardown.md) | 菜单、工具栏、主界面、右键菜单完成能力拆解 |
| 需求 | [feature-matrix.md](../02-requirements/feature-matrix.md) | 240 个唯一 ID，优先级与里程碑可复算 |
| 需求 | [feature-specs.md](../02-requirements/feature-specs.md) | 每项有实现要点与可测试验收标准 |
| 需求 | [evaluation.md](../02-requirements/evaluation.md) | 每项有保留/简化/裁剪/延后结论 |
| 设计 | [architecture.md](../03-design/architecture.md) | 分层、数据模型、线程与 FFI 边界明确 |
| 设计 | [crate-contracts.md](../03-design/crate-contracts.md) | 跨 crate 公开签名与内存所有权冻结 |
| 设计 | [dart-architecture.md](../03-design/dart-architecture.md) | Dart/Rust 边界、渲染、事件与命令规则明确 |
| 设计 | [ui-design.md](../03-design/ui-design.md) | 三平台统一 UI，配置与令牌支持后期调整 |
| 设计 | [shortcuts.md](../03-design/shortcuts.md) | 三平台绑定、命令 ID、需求追溯与冲突规则成文 |
| 设计 | [scripting.md](../03-design/scripting.md) | Lua/WASM 能力边界与安全模型明确，实现留到 M6 |
| 设计 | [performance.md](../03-design/performance.md) | 内存预算、流式读写、虚拟滚动与基准方法明确 |
| 设计 | [replication-process.md](../03-design/replication-process.md) | 调研到交付的流程与门禁明确 |

### M0 退出条件

- 需求三表情报一致，汇总数字由逐行数据复算。
- 文档相对链接有效，不出现第三方商业产品名称。
- 命令域统一，快捷键不存在未声明冲突。
- 性能数字标明目标或实测，不混淆状态。

## 3. M1：核心引擎与最小垂直切片

### 3.1 核心 crate

| crate | M1 范围 | 关键不变量 |
| --- | --- | --- |
| `tekal-core` | 分段缓冲区、行索引、位置、选区、撤消、文档状态 | 长度守恒、索引一致、撤消/重做可逆 |
| `tekal-encoding` | BOM、编码检测、编解码、往返 | 可表示字符往返无损，BOM 处理幂等 |
| `tekal-search` | 字面、转义、正则、数字范围、模糊 | 偏移合法、Unicode 边界正确、可取消 |
| `tekal-data` | CSV 解析/序列化、排序、去重、统计 | 写读回环、格式保持、精度与溢出策略明确 |
| `tekal-diff` | 行级与字符级差异、unified 输出 | 差异区间稳定、上下文边界正确 |
| `tekal-highlight` | 词法高亮、折叠区间 | token 不重叠、UTF-8 边界正确、折叠可重复 |

### 3.2 工程垂直切片

- `tekal-ffi` 实现文档打开、读取、编辑、撤消/重做、保存、重开、位置换算和搜索会话。
- 文件字节在 FFI 边界完成检测、解码和编码；句柄与字符串所有权严格遵守契约。
- Flutter 外壳只做最小窗口、引擎加载、命令注册表和快捷键核对，不扩展完整 M2 界面。
- Linux 构建由 `app/linux/CMakeLists.txt` 的 `tekal_ffi_build` target 调用 `cargo build -p tekal-ffi --release`，并将 `libtekal_ffi.so` 安装到 Flutter bundle 的 `lib/` 目录。Dart 加载器在显式路径和环境变量之后优先尝试 bundle 的 `lib/`，再回退到可执行目录及开发环境路径。

### 3.3 M1 退出条件

1. `cargo build --workspace` 与 `cargo test --workspace` 通过。
2. `flutter build linux` 通过，且 bundle 的 `lib/libtekal_ffi.so` 存在并导出 `tekal_doc_open`。
3. 撤消/重做、缓冲区长度、行索引、编码往返有不变量测试。
4. 快捷键主表与命令注册表一致，默认绑定无冲突。
5. 命名检查通过，未验证项如实记录。

## 4. M2：完整界面外壳

范围来自矩阵中 M2 的 FILE、EDIT、VIEW、CONV、INST、NAV、WIN、CONF、EXT、PLT 项。

- 标签页、菜单栏、工具栏、侧边面板栈、状态栏和上下文工具条。
- 命令注册表成为菜单、工具栏、右键菜单、命令面板和快捷键的唯一来源。
- 设置框架、主题令牌、配置档、工作区保存与恢复。
- 三平台共用一套 Flutter 界面；平台差异集中在 `lib/platform/`。
- 键盘可达、焦点顺序、IME、拖放和文件对话框完成基础适配。
- 补齐编码检测元数据的 FFI 接口，向 Dart 暴露检测到的编码、置信度、BOM 状态及候选结果，供状态栏和编码切换使用。该接口是 M2 待补项，M1 不扩展当前 FFI API。

M2 不实现完整搜索、表格、语法和大文件能力，这些分别在 M3–M5 交付。

## 5. M3：查找替换与多选区

- 增量查找、替换、五种匹配模式和匹配选项。
- 跨文件查找替换、预览确认、任务取消与结果版本控制。
- 多光标、多选区、矩形选区、选区内查找。
- 筛选工具栏、代码片段、收藏夹和基础链接打开。
- 搜索性能门槛：常用文件输入后 200 ms 内出首批结果，大文件不阻塞 UI。

## 6. M4：语法、大文件与差异

- 语法高亮、按缩进折叠、大纲、符号导航和迷你地图。
- 8–64 MiB 惰性索引，>64 MiB 内存映射、快速查看和虚拟滚动。
- 流式保存、原子替换、外部变更监听、分段导航。
- 行级/字符级差异、同步滚动、忽略选项和差异报告。
- 大文件打开、滚动、保存的内存与耗时达到 [performance.md](../03-design/performance.md) 的目标。

## 7. M5：表格数据

- CSV/TSV/DSV 模式、自定义格式、表头冻结、单元格编辑。
- 列增删插移、隐藏、宽度、引号规范化、行合并与转置。
- 多键排序、自然序、筛选、去重、列统计和 CSV 验证。
- 大 CSV 增量解析，目标为 1 GiB 文件内存低于 200 MiB。
- 数据透视/逆透视仍按评估结果留到 M6 复核，不默认进入 M5 必交付范围。

## 8. M6：扩展与自动化

- Lua 脚本宿主、命令 API、宏录制与回放。
- WASM 插件沙箱、能力授权、版本协商和插件生命周期。
- 外部工具、配置导入导出。
- AI 只在用户明确需求后单独评估 Provider、隐私和密钥管理，不阻塞编辑器主线。

脚本与插件的具体边界见 [scripting.md](../03-design/scripting.md)。

## 9. M7：三平台交付

- Windows/macOS 构建、打包、签名与发布流程。
- 文件关联、通知、剪贴板、DPI、窗口几何和原生对话框。
- 三平台安装、升级、卸载与崩溃恢复验证。
- 同一工作区和同一脚本在三平台行为一致。

Windows/macOS 打包与签名不在 Issue #3 范围。

## 10. M8：性能硬化

- 建立打开、编辑、搜索、替换、CSV、保存、滚动和启动的完整基准集。
- `scripts/bench.sh` 作为显式基准门禁：先检查 workspace 是否存在 `bench` 目标，未配置时输出“未配置 bench”并以非零退出，禁止把 lib 单元测试空跑当作基准通过；M8 建立基准目标后脚本才进入正常性能回归流程。
- 调优线程池、缓存、行索引、分段合并和流式读写。
- 增加内存预算监控、降级策略和性能回归门禁。
- 对长时运行、超大文档、低内存设备做稳定性验证。

## 11. Issue #3 验收映射

| Issue 验收条件 | 对应里程碑 | 证据 |
| --- | --- | --- |
| `cargo build/test --workspace` 通过 | M1 | 真实命令、退出码与测试输出 |
| Flutter Linux 可构建 | M1 | `flutter build linux` 输出，以及 bundle `lib/libtekal_ffi.so` 与 `nm -D` 导出检查 |
| 核心不变量有属性测试 | M1 | core/encoding 测试名称与结果 |
| 三系统快捷键成文且与注册表一致 | M0 + M1 最小注册表 | `shortcuts.md` 主表、注册表一致性测试 |
| 文档无第三方商业产品名称 | M0 | `bash scripts/check-naming.sh` 与人工范围核对 |

## 12. 范围控制与当前状态

- Issue #3 当前工作分支为 `feat/m0-m1-foundation`，状态以实际工作树和测试结果为准。
- M0 文档在本轮补齐后进入交叉链接、数量、命令 ID 和命名门禁核对。
- M1 代码是否通过构建、测试和 Flutter 构建，必须由执行者报告真实结果；本文不预先声明通过。
- Windows/macOS 打包签名、AI 能力、数据透视表不属于 Issue #3。
- 新增需求必须先更新矩阵与评估，再调整本路线图。
