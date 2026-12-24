# Tekal Editor 文档索引

本仓库是 **Tekal Editor** 的设计与实现仓库。产品定位为一款跨 Windows / Linux / macOS 的高性能文本与数据编辑器，
面向大文件、日志分析、CSV 数据处理与日常代码编辑场景。

> 命名约定：本文档体系中不出现任何第三方商业产品名称。对标产品的功能全集统一以「**对标编辑器**」指代，
> 其公开文档与命令参考是本项目功能调研与需求追溯的基准来源。全部实现均为独立重写，不复制任何第三方源码、图标或资源。

## 目录

| 文档 | 内容 |
| --- | --- |
| [01-research/feature-inventory.md](01-research/feature-inventory.md) | 对标产品功能全集调研：17 个命令分类、758 条命令、特性亮点 |
| [01-research/ui-teardown.md](01-research/ui-teardown.md) | 界面拆解：菜单栏、工具栏、主界面、右键菜单、状态栏 |
| [02-requirements/feature-matrix.md](02-requirements/feature-matrix.md) | **需求功能清单矩阵**（240 项，含来源命令 / 优先级 / 里程碑 / 难度） |
| [02-requirements/feature-specs.md](02-requirements/feature-specs.md) | 逐项需求描述（参照实现行为 → 本产品实现要点 → 差异 → 验收标准） |
| [02-requirements/evaluation.md](02-requirements/evaluation.md) | 逐项评估（价值 / 成本 / 风险 / 结论 / 裁剪建议） |
| [03-design/architecture.md](03-design/architecture.md) | 总体架构：Rust 核心 + Flutter UI + FFI 分层 |
| [03-design/crate-contracts.md](03-design/crate-contracts.md) | crate 公开 API 契约与内存所有权约定 |
| [03-design/dart-architecture.md](03-design/dart-architecture.md) | Dart 外壳分层、渲染、事件与命令注册表约定 |
| [03-design/ui-design.md](03-design/ui-design.md) | 全新 UI 方案（可迭代） |
| [03-design/shortcuts.md](03-design/shortcuts.md) | 三系统快捷键映射规范 |
| [03-design/scripting.md](03-design/scripting.md) | 宏 / 插件新体系（Lua + WASM），替代不可跨平台脚本方案 |
| [03-design/performance.md](03-design/performance.md) | 内存占用与读写优化设计 |
| [03-design/replication-process.md](03-design/replication-process.md) | 复刻一款软件的流程与规范 |
| [04-milestones/roadmap.md](04-milestones/roadmap.md) | 里程碑规划与依赖关系 |
| [PROJECT.md](../PROJECT.md) | 本仓工程规范（唯一自定义写入入口） |

## 术语

| 术语 | 含义 |
| --- | --- |
| 核心引擎 | Rust 实现的纯逻辑层，不依赖任何 GUI 框架 |
| 外壳 | Flutter 实现的界面层 |
| 配置档 | 针对某类文件类型的一组设置（字体 / 缩进 / 高亮 / 快捷键） |
| 群组 | 一个窗口内的一组标签页 |
| 面板 | 可停靠的辅助视图（大纲 / 收藏夹 / 搜索结果 / 标记） |
| 大文件模式 | 超过阈值时启用的流式 / 内存映射加载策略 |
