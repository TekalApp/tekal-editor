# Dart 外壳架构约定

> 本文定义 Flutter 外壳侧的**边界规则与模块划分**，
> 与 [crate-contracts.md](crate-contracts.md)（Rust 侧契约）互为镜像。
> 两者共同构成「哪些逻辑放哪边」的判定依据。

## 1. 分层铁律

```
app/lib/
├── main.dart              应用入口：窗口创建、主题加载、引擎初始化
├── core/                  与 Rust 引擎通信的**唯一**通道
│   ├── ffi/               dart:ffi 绑定与原生符号加载
│   ├── handles.dart       句柄封装（DocHandle / SessionHandle）与生命周期
│   ├── engine.dart        抽象接口 EditorEngine（便于替换实现与测试）
│   ├── ffi_engine.dart    EditorEngine 的 FFI 实现
│   ├── errors.dart        TekalError 码 → Dart 异常映射
│   └── events.dart        事件队列轮询与领域事件模型
├── model/                 不可变视图模型（由引擎数据构造，无业务逻辑）
│   ├── document_view.dart 文档视图状态（路径、脏、行数、编码、只读）
│   ├── editor_state.dart  编辑器状态（选区、光标、模式）
│   └── commands.dart      命令注册表的 Dart 侧镜像（ID / 名称 / 快捷键）
├── ui/                    界面组件
│   ├── shell/             主窗口骨架：菜单栏、标签栏、编辑区、面板栈、状态栏
│   ├── editor/            文本渲染与输入处理
│   ├── panels/            大纲 / 书签 / 标记 / 片段 / 收藏夹 / 搜索结果
│   ├── menus/             菜单栏与上下文菜单（由命令注册表生成）
│   └── dialogs/           设置、另存为、查找替换等对话框
├── theme/                 令牌化主题
└── platform/              平台适配（**唯一允许出现平台分支的目录**）
```

### 铁律

1. **文本语义只在 Rust**。Dart 侧不得实现：行拆分、编码转换、正则匹配、
   编辑原语（插入/删除/替换）、行列换算、撤消栈管理。
2. **Dart 不持有全文**。除小文件外，Dart 侧不得出现持有整个文档 `String` 的字段。
   渲染只按可见窗口向 Rust 拉取行片段。
3. **平台分支只允许出现在 `lib/platform/`**。其余代码不得出现
   `Platform.isWindows` / `Platform.isMacOS` / `Platform.isLinux`。
4. **状态单向流动**：
   `Rust 事件 → Dart 状态 → UI` 与 `UI 事件 → 命令 → Rust`。
   不允许 UI 直接写引擎状态字段。
5. **句柄即所有权**。Dart 侧持有 `DocHandle`（整数），不持有任何原生指针。
   文档关闭时必须释放句柄；用 `try/finally` 或 `dispose()` 保证释放。

## 2. 引擎抽象

Dart 侧定义抽象接口，使 UI 不依赖 FFI 细节，并允许用纯 Dart 实现做测试：

```dart
// lib/core/engine.dart
abstract class EditorEngine {
  Future<DocHandle> openFile(String path);
  Future<DocHandle> openBytes(Uint8List bytes, {String? name});

  Future<void> closeDoc(DocHandle doc);
  Future<DocSnapshot> snapshot(DocHandle doc);
  Future<List<String>> lines(DocHandle doc, int fromLine, int toLine);
  Future<LineSpan> lineSpan(DocHandle doc, int line);

  Future<void> insert(DocHandle doc, int offset, String text);
  Future<void> deleteRange(DocHandle doc, int start, int end);
  Future<void> undo(DocHandle doc);
  Future<void> redo(DocHandle doc);
  Future<void> save(DocHandle doc, String path, SaveOptions options);

  Future<SearchResults> search(DocHandle doc, SearchQuery query);
  Future<void> pollEvents(void Function(DomainEvent event) onEvent);
  void dispose();
}
```

> `EditorEngine` 的实现有两个：
> `FfiEditorEngine`（生产）与 `InMemoryEngine`（测试用纯 Dart 替身）。
> UI 层只依赖抽象接口。

## 3. FFI 规则

| 规则 | 说明 |
| --- | --- |
| 动态库名 | Linux `libtekal_ffi.so`、macOS `libtekal_ffi.dylib`、Windows `tekal_ffi.dll` |
| 加载位置 | `lib/core/ffi/library.dart` 集中处理；查找顺序：环境变量 `TEKAL_FFI_PATH` → 可执行文件同级目录 → `build/` 产物目录 |
| 字符串传递 | 一律 UTF-8 字节 + 长度；禁止传 Dart String 指针 |
| 内存释放 | Rust 返回的 `*mut u8` 必须用 `tekal_string_free` 释放，**恰好一次**；Dart 侧用 `try/finally` 包裹 |
| 错误处理 | 返回码非 0 时调用 `tekal_last_error` 取错误文本，抛出对应 Dart 异常 |
| 调用线程 | FFI 调用同步执行；耗时操作（跨文件搜索）必须走 Rust 侧后台线程 + 事件回传，不得阻塞 UI 线程 |

## 4. 渲染模型

### 4.1 虚拟滚动

编辑区使用 `CustomPainter` 或 `RenderObject` 自绘，不使用「每行一个 Widget」的列表。

- 只向 Rust 请求 `[firstVisibleLine, lastVisibleLine]` 的行片段；
- 视口外加 1–2 行的缓冲，避免快速滚动时空白；
- 行的像素高度由字体度量决定，缓存每行的高度与 y 偏移（前缀和数组）；
- 滚动条位置由总行数与行高估算得出。

### 4.2 文本渲染

- 使用 `TextPainter` 逐行渲染，或将可见行拼成一段 `TextSpan` 批量渲染；
- 语法高亮 token 由 Rust 返回（`highlight_lines`），Dart 只负责按 class 映射主题令牌；
- 查找命中高亮、当前行高亮、选区背景均为绘制层，不影响文本数据。

### 4.3 输入处理

| 输入 | 处理 |
| --- | --- |
| 文本输入 | 通过 IME 提交文本 → 调用 Rust `insert` |
| 方向键 / 退格 / 删除 | 转换为「移动光标」或「删除区间」命令 → Rust |
| 剪贴板 | 平台适配层读写；粘贴内容为纯文本 |
| 多选区 | Ctrl/Option + 点击追加选区；Cmd/Ctrl + 拖拽选择单词 |

## 5. 事件模型

Rust 侧维护事件队列，Dart 侧在每帧开始时轮询：

```dart
sealed class DomainEvent {}
class DocumentChanged extends DomainEvent { final DocHandle doc; final bool dirty; }
class LinesInvalidated extends DomainEvent { final DocHandle doc; final int fromLine; final int toLine; }
class SearchProgress extends DomainEvent { final int found; final int total; }
class SearchFinished extends DomainEvent { final List<Span> matches; }
class EngineNotice extends DomainEvent { final String message; final NoticeLevel level; }
class ModeChanged extends DomainEvent { final DocHandle doc; final DocMode mode; }
```

- 事件按「文档已变更 → 行失效 → 搜索结果」顺序处理；
- 搜索结果必须带**查询版本号**，过期结果直接丢弃（防止旧查询覆盖新查询结果）。

## 6. 状态管理

- 使用 `ChangeNotifier` + `InheritedNotifier` 或等价的轻量方案；
- 不引入重量级状态管理依赖；
- 状态对象不可变，变更时整体替换；
- 编辑器状态（光标/选区/滚动）变更频率高，与低频状态（文档列表/设置）分离，
  避免整树重建。

## 7. 主题

```dart
class ThemeTokens {
  final Color bg, surface, surfaceAlt, border, text, textDim;
  final Color accent, accentFg, selection, highlight, currentLine;
  final Color findMatch, findMatchCurrent, error, warning, success;
  final Map<int, Color> syntax;   // StyleClass.id -> 颜色
  final double radius, gap, borderWidth, rowHeight;
  final String uiFont, monoFont;
  final double fontSize, lineHeight;
}
```

- 亮色/暗色两套内置主题，跟随系统，可手动覆盖；
- **禁止在组件中硬编码颜色**，一律取自令牌；
- 语法配色与 UI 配色分离，可独立自定义。

## 8. 菜单与命令

- 命令注册表的 **Dart 侧镜像**只保存元数据（ID、显示名、分类、快捷键、启用条件），
  执行仍交由 Rust 或 Dart 的对应执行器；
- 菜单栏、右键菜单、工具栏、命令面板**全部由这份镜像生成**；
- 快捷键按平台从注册表读取（Windows、Linux、macOS 三套独立绑定），Dart 侧不硬编码按键。

## 9. 测试要求

| 层级 | 位置 | 覆盖 |
| --- | --- | --- |
| 单元测试 | `app/test/` | 状态模型、命令注册表、主题映射、事件解析 |
| Widget 测试 | `app/test/` | 菜单生成、标签页交互、状态栏显示 |
| 集成测试 | `app/integration_test/` | 打开文件 → 编辑 → 撤销 → 保存 → 重开 |
| 引擎替身 | `app/test/support/in_memory_engine.dart` | 让 UI 测试不依赖原生库 |

## 10. 禁止事项清单

| 禁止 | 原因 |
| --- | --- |
| 在 Dart 中实现正则匹配 | 与 Rust 引擎语义不一致，且分词行为会漂移 |
| 在 Dart 中拆分行 / 换算行列 | 编码与换行语义必须唯一 |
| 在 Dart 中持有全文 | 破坏内存预算 |
| 在 UI 组件中硬编码颜色 | 破坏主题可配置性 |
| 在 UI 组件中硬编码快捷键 | 破坏三平台映射 |
| 直接操作 FFI 句柄整数 | 绕过生命周期管理，导致泄漏或悬垂 |