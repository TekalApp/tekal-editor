# 快捷键规范（三系统映射）

> 本文是默认快捷键的**设计事实来源**。命令注册表保存命令元数据，并按平台引用本文绑定；菜单、工具栏、右键菜单和命令面板不得自行定义按键。
> 命令域与 [PROJECT.md](../../PROJECT.md) 第 5.1 节一致，需求编号回溯到 [feature-matrix.md](../02-requirements/feature-matrix.md)。

## 1. 平台修饰键模型

| 语义 | Windows | Linux | macOS |
| --- | --- | --- | --- |
| 主修饰键 | `Ctrl` | `Ctrl` | `Cmd` |
| 次修饰键 | `Alt` | `Alt` | `Option` |
| 控制键 | `Ctrl` | `Ctrl` | `Control` |
| 移动/选择 | `Shift` | `Shift` | `Shift` |
| 功能键 | `F1`–`F12` | `F1`–`F12` | `F1`–`F12`，部分键盘需配合 `fn` |

规则：

1. 命令只声明语义 ID，例如 `file.save`；代码中不得出现 `Ctrl+S` 一类硬编码判断。
2. Windows、Linux、macOS 三列独立存储，不能把 Windows 列做字符串替换后当作 macOS 绑定。
3. macOS 主修饰键使用 `Cmd`，次修饰键使用 `Option`；Windows/Linux 使用 `Ctrl`/`Alt`。
4. 主表未列出的组合不分配默认行为。系统保留组合不得绑定。

## 2. 默认绑定主表

主表列顺序固定为：命令 ID、作用域、Windows、Linux、macOS、需求追溯、说明。`—` 表示该平台无默认绑定。作用域取值仅为 `global`、`editor`、`table`。

| 命令 ID | 作用域 | Windows | Linux | macOS | 需求追溯 | 说明 |
| --- | --- | --- | --- | --- | --- | --- |
| `file.new` | global | Ctrl+N | Ctrl+N | Cmd+N | FILE-01 | |
| `file.open` | global | Ctrl+O | Ctrl+O | Cmd+O | FILE-03 | |
| `file.openRecent` | global | Ctrl+Shift+O | Ctrl+Shift+O | Cmd+Shift+O | FILE-04 | |
| `file.quickOpen` | global | Ctrl+P | Ctrl+P | Cmd+P | NAV-11 | 快速打开文件，与命令面板分开 |
| `file.save` | global | Ctrl+S | Ctrl+S | Cmd+S | FILE-06 | |
| `file.saveAs` | global | Ctrl+Shift+S | Ctrl+Shift+S | Cmd+Shift+S | FILE-07 | |
| `file.saveAll` | global | Ctrl+Alt+S | Ctrl+Alt+S | Cmd+Option+S | FILE-08 | |
| `file.close` | global | Ctrl+W | Ctrl+W | Cmd+W | FILE-05 | |
| `file.closeAll` | global | Ctrl+Shift+W | Ctrl+Shift+W | Cmd+Shift+W | FILE-05、WIN-01 | 不与关闭窗格共用绑定 |
| `file.reload` | global | Ctrl+R | Ctrl+R | Cmd+R | FILE-12 | macOS 使用标准重载键 |
| `file.print` | global | Ctrl+Alt+P | Ctrl+Alt+P | Cmd+Option+P | FILE-21 | P2/M7；避开快速打开与打印的标准主键冲突 |
| `file.copyPath` | global | — | — | — | INST-11 | 仅提供第 5 节二次按键别名 |
| `file.quit` | global | Alt+F4 | Ctrl+Alt+Q | Cmd+Q | PLT-02 | 跟随各平台退出惯例 |
| `edit.undo` | global | Ctrl+Z | Ctrl+Z | Cmd+Z | EDIT-01 | |
| `edit.redo` | global | Ctrl+Y | Ctrl+Y | Cmd+Shift+Z | EDIT-01 | Windows/Linux 另有 Ctrl+Shift+Z 别名 |
| `edit.cut` | global | Ctrl+X | Ctrl+X | Cmd+X | EDIT-05 | |
| `edit.copy` | global | Ctrl+C | Ctrl+C | Cmd+C | EDIT-05 | |
| `edit.paste` | global | Ctrl+V | Ctrl+V | Cmd+V | EDIT-05 | |
| `edit.selectAll` | global | Ctrl+A | Ctrl+A | Cmd+A | EDIT-22 | |
| `edit.goto` | global | Ctrl+G | Ctrl+G | Cmd+Option+G | EDIT-29 | 统一跳转到行/列/偏移 |
| `edit.multiCursorNext` | editor | Ctrl+D | Ctrl+D | Cmd+D | EDIT-19 | 添加下一个匹配选区 |
| `edit.selectAllOccurrences` | editor | Ctrl+Shift+A | Ctrl+Shift+A | Cmd+Shift+A | EDIT-19 | |
| `edit.indent` | editor | Tab | Tab | Tab | EDIT-18、CONV-03 | 有选区时增加缩进 |
| `edit.unindent` | editor | Shift+Tab | Shift+Tab | Shift+Tab | EDIT-18、CONV-03 | |
| `edit.moveLineUp` | editor | Alt+Up | Alt+Up | Cmd+Option+Up | EDIT-27 | |
| `edit.moveLineDown` | editor | Alt+Down | Alt+Down | Cmd+Option+Down | EDIT-27 | |
| `edit.duplicateLine` | editor | Ctrl+Shift+D | Ctrl+Shift+D | Cmd+Shift+D | INST-08 | |
| `edit.deleteLine` | editor | Ctrl+Shift+K | Ctrl+Shift+K | Cmd+Shift+K | EDIT-11 | |
| `search.find` | global | Ctrl+F | Ctrl+F | Cmd+F | SRCH-01 | |
| `search.replace` | global | Ctrl+H | Ctrl+H | Cmd+Option+F | SRCH-02 | 避开 macOS Cmd+H 隐藏应用 |
| `search.findNext` | global | F3 | F3 | Cmd+G | SRCH-03 | |
| `search.findPrev` | global | Shift+F3 | Shift+F3 | Cmd+Shift+G | SRCH-03 | |
| `search.findInFiles` | global | Ctrl+Shift+F | Ctrl+Shift+F | Cmd+Shift+F | SRCH-14 | |
| `search.replaceInFiles` | global | Ctrl+Shift+H | Ctrl+Shift+H | Cmd+Shift+Option+F | SRCH-15 | |
| `bookmark.toggle` | editor | Ctrl+F2 | Ctrl+F2 | Cmd+F2 | NAV-01 | |
| `bookmark.next` | editor | F2 | F2 | F2 | NAV-02 | 与表格编辑键分开 |
| `bookmark.prev` | editor | Shift+F2 | Shift+F2 | Shift+F2 | NAV-02 | |
| `convert.comment` | editor | Ctrl+/ | Ctrl+/ | Cmd+/ | CONV-04 | 命令域为 `convert` |
| `convert.uncomment` | editor | Ctrl+Shift+/ | Ctrl+Shift+/ | Cmd+Shift+/ | CONV-04 | |
| `view.toggleWordWrap` | global | Alt+Z | Alt+Z | Option+Z | VIEW-01 | |
| `view.toggleMinimap` | global | Ctrl+Shift+M | Ctrl+Shift+M | Cmd+Shift+M | VIEW-15 | M4 |
| `view.toggleSidebar` | global | Ctrl+B | Ctrl+B | Cmd+B | VIEW-13 | |
| `view.zoomIn` | global | Ctrl+Plus | Ctrl+Plus | Cmd+Plus | VIEW-04、VIEW-20 | `Plus` 为逻辑加号键 |
| `view.zoomOut` | global | Ctrl+Minus | Ctrl+Minus | Cmd+Minus | VIEW-04、VIEW-20 | `Minus` 为逻辑减号键 |
| `view.zoomReset` | global | Ctrl+0 | Ctrl+0 | Cmd+0 | VIEW-04、VIEW-20 | |
| `view.fullscreen` | global | F11 | F11 | Cmd+Ctrl+F | VIEW-23、WIN-20 | macOS 使用系统全屏惯例 |
| `view.focusMode` | global | Alt+F11 | Alt+F11 | Cmd+Option+F11 | VIEW-23 | 专注模式，不等于系统全屏 |
| `tools.commandPalette` | global | Ctrl+Shift+P | Ctrl+Shift+P | Cmd+Shift+P | NAV-11、EXT-03、WIN-22 | 命令、文件、符号、设置统一入口 |
| `tools.settings` | global | Ctrl+, | Ctrl+, | Cmd+, | CONF-01 | 跟随平台偏好设置惯例 |
| `window.nextTab` | global | Ctrl+Tab | Ctrl+Tab | Cmd+Option+Right | WIN-01、WIN-14 | |
| `window.prevTab` | global | Ctrl+Shift+Tab | Ctrl+Shift+Tab | Cmd+Option+Left | WIN-01、WIN-14 | |
| `window.splitHorizontal` | global | Ctrl+\ | Ctrl+\ | Cmd+\ | WIN-03 | |
| `window.splitVertical` | global | Ctrl+Shift+\ | Ctrl+Shift+\ | Cmd+Option+\ | WIN-03 | |
| `window.closePane` | global | Ctrl+Shift+F4 | Ctrl+Shift+F4 | Cmd+Option+W | WIN-03、WIN-15 | 避开 `file.closeAll` |
| `insert.dateTime` | editor | Shift+F5 | Shift+F5 | Cmd+Shift+I | INST-01 | |
| `insert.specialChar` | editor | Ctrl+Shift+I | Ctrl+Shift+I | Cmd+Option+I | INST-02 | |
| `csv.toggleMode` | global | Ctrl+Alt+C | Ctrl+Alt+C | Cmd+Option+C | TABL-02 | |
| `csv.nextCell` | table | Alt+Shift+Right | Alt+Shift+Right | Option+Shift+Right | TABL-05、TABL-06 | 仅表格焦点生效 |
| `csv.prevCell` | table | Alt+Shift+Left | Alt+Shift+Left | Option+Shift+Left | TABL-05、TABL-06 | 仅表格焦点生效 |
| `csv.editCell` | table | Enter | Enter | Enter | TABL-06 | 进入编辑；再次 Enter 提交，Esc 取消 |
| `help.shortcuts` | global | F1 | F1 | Cmd+Option+/ | WIN-22 | macOS 避开 Cmd+/ 注释 |

## 3. 命令注册表对接

### 3.1 注册表字段

| 字段 | 类型/规则 | 核对方式 |
| --- | --- | --- |
| `id` | `<域>.<动作>`，全局唯一 | 正则 + 集合去重 |
| `category` | 命令面板与菜单分类 | 枚举校验 |
| `requirement_ids` | 一个或多个矩阵 ID | 每个 ID 必须存在于矩阵 |
| `default_bindings` | `windows`、`linux`、`macos` 三个数组 | 与本文主表逐项比较 |
| `scope` | `global` / `editor` / `table` | 枚举校验 |
| `enable_when` | 启用条件 | 测试只读、无选区、非表格等状态 |
| `execute` | 执行器引用 | 启动时验证存在 |

注册表条目示例（仅说明字段，不构成第二份绑定源）：

```json
{
  "id": "file.save",
  "category": "file",
  "requirement_ids": ["FILE-06"],
  "scope": "global",
  "default_bindings": {
    "windows": ["Ctrl+S"],
    "linux": ["Ctrl+S"],
    "macos": ["Cmd+S"]
  }
}
```

### 3.2 绑定格式

- 按键序列使用 `+` 连接，例如 `Ctrl+Shift+P`。
- 修饰键顺序固定为 `Ctrl`/`Cmd`、macOS 可追加 `Ctrl`、`Alt`/`Option`、`Shift`，后接逻辑键名。
- 逻辑键名使用 `Plus`、`Minus`、`Up`、`Down`、`Left`、`Right`、`Enter`、`Tab`、`Esc`、`F1`–`F12` 或单个字符。
- 主表中的 `—` 在注册表中表示为空数组，不填写占位字符串。
- 别名与二次按键序列单独存储，不混入主绑定数组。

### 3.3 必须自动执行的检查

1. 命令 ID 唯一，且只使用第 4 节列出的命令域。
2. 主表每个命令 ID 在注册表中存在；注册表每个默认绑定命令在主表中存在。
3. `requirement_ids` 全部存在，不能指向已删除或拼写错误的 ID。
4. 同一平台、同一作用域、同一按键序列只能属于一个命令。
5. 别名只能指向该命令本身，不能指向另一个命令。
6. macOS 列不得出现 `Ctrl` 作为主修饰键，也不得把 `Option` 写成 `Alt`。
7. 系统保留组合与第 6 节冲突表不得被默认绑定占用。
8. 菜单、工具栏、右键菜单、命令面板只保存命令 ID，不保存第二份按键文本。

## 4. 命令域与需求模块

| 命令域 | 需求模块 | 示例 |
| --- | --- | --- |
| `file` | FILE | `file.save` |
| `edit` | EDIT | `edit.undo` |
| `search` | SRCH | `search.findNext` |
| `view` | VIEW | `view.toggleSidebar` |
| `convert` | CONV | `convert.comment` |
| `insert` | INST | `insert.dateTime` |
| `bookmark` | NAV 的书签部分 | `bookmark.next` |
| `csv` | TABL | `csv.editCell` |
| `window` | WIN | `window.nextTab` |
| `tools` | EXT、CONF、通用工具 | `tools.commandPalette` |
| `macro` | EXT-04/05 | `macro.toggleRecording` |
| `plugin` | EXT-06/07 | `plugin.openManager` |
| `help` | 帮助与快捷键速查 | `help.shortcuts` |

禁止使用 `nav`、`win`、`tbl` 作为命令域。需求矩阵中的模块前缀不是命令域别名。

## 5. 二次按键序列与别名

二次按键序列只作为可选别名，主路径仍是第 2 节直接绑定。前缀为 `Ctrl+K`（Windows/Linux）或 `Cmd+K`（macOS），超时默认 1.5 秒；超时后取消序列，不吞掉后续独立按键。

| Windows / Linux 序列 | macOS 序列 | 命令 ID | 需求追溯 |
| --- | --- | --- | --- |
| Ctrl+K Ctrl+S | Cmd+K Cmd+S | `file.saveAll` | FILE-08 |
| Ctrl+K Ctrl+F | Cmd+K Cmd+F | `search.findInFiles` | SRCH-14 |
| Ctrl+K Ctrl+H | Cmd+K Cmd+Option+F | `search.replaceInFiles` | SRCH-15 |
| Ctrl+K Ctrl+B | Cmd+K Cmd+B | `bookmark.toggle` | NAV-01 |
| Ctrl+K Ctrl+G | Cmd+K Cmd+Option+G | `edit.goto` | EDIT-29 |
| Ctrl+K Ctrl+C | Cmd+K Cmd+C | `file.copyPath` | INST-11 |

显式单键别名：

| 平台 | 别名 | 主命令 | 说明 |
| --- | --- | --- | --- |
| Windows/Linux | Ctrl+Shift+Z | `edit.redo` | 与 Ctrl+Y 等价 |
| Windows/Linux | Ctrl+= | `view.zoomIn` | 部分键盘布局下加号键输出 `=` |

别名不得参与冲突表的“另一命令”判定，但必须保证主命令与别名指向一致。

## 6. 系统冲突与保留键

### 6.1 macOS

| 系统组合 | 处理 |
| --- | --- |
| Cmd+H 隐藏应用 | 不绑定；替换使用 Cmd+Option+F |
| Cmd+Q 退出应用 | `file.quit` 使用 Cmd+Q |
| Cmd+M 最小化 | 不绑定 |
| Cmd+Tab 切换应用 | 不绑定 |
| Cmd+, 偏好设置 | `tools.settings` 使用 Cmd+, |
| Cmd+Space 输入法 | 不绑定 |
| Ctrl+Tab 系统切标签 | 不使用；标签切换使用 Cmd+Option+Left/Right |
| Cmd+/ 注释 | `convert.comment` 使用；帮助使用 Cmd+Option+/ |

### 6.2 Windows / Linux

| 组合 | 处理 |
| --- | --- |
| Ctrl+T、Ctrl+Shift+T | 不绑定 |
| Ctrl+Shift+N | 不绑定 |
| F5 | 不绑定 |
| Alt+F4 | Windows 退出；Linux 不使用 |
| Ctrl+Alt+Q | Linux 退出；Windows 不使用 |

浏览器常用组合不是桌面应用的系统保留键，但本项目仍避开没有对应需求的 Ctrl+T 系列，减少用户误触。

## 7. 文本输入基础键

以下属于文本输入域，不登记为全局命令。平台差异按各系统文本编辑惯例处理。

| 行为 | Windows / Linux | macOS |
| --- | --- | --- |
| 光标移动 | 方向键 | 方向键 |
| 按词移动 | Ctrl+Left/Right | Option+Left/Right |
| 行首/行尾 | Home/End | Cmd+Left/Right |
| 文档首/尾 | Ctrl+Home/End | Cmd+Up/Down |
| 翻页 | PageUp/PageDown | PageUp/PageDown |
| 扩展选区 | Shift+方向键 | Shift+方向键 |
| 删除/退格 | Delete/Backspace | Delete/Backspace |
| 取消 | Esc | Esc |

`Tab`/`Shift+Tab` 在编辑器作用域映射为缩进命令；在表格作用域用于单元格导航。输入法组合文本期间不触发命令快捷键。

## 8. 自定义、冲突与速查表

- 默认绑定来自主表；用户覆盖保存在按平台独立的配置中，不回写主表。
- 新增绑定时检查同平台、同作用域冲突，并提供“替换 / 取消”；替换必须显示旧命令。
- 导入配置先校验命令 ID、平台、作用域和冲突，再整体应用；失败不留下半份配置。
- 提供“按平台重置为默认”，重置只影响快捷键，不影响菜单或工具栏自定义。
- 设置中的速查表由当前注册表和用户绑定在运行时生成，不维护第二份手写清单。
- 导出速查表时包含平台、作用域、命令 ID 和当前绑定，便于核对。
