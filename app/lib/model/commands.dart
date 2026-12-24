import 'dart:async';

import '../platform/platform_adapter.dart';

enum CommandScope { global, editor, table }

enum CommandEnablement { always, documentOpen, textSelection, tableMode }

enum CommandCategory {
  file('文件'),
  edit('编辑'),
  search('搜索'),
  view('视图'),
  convert('转换'),
  insert('插入'),
  bookmark('书签'),
  csv('表格'),
  window('窗口'),
  tools('工具'),
  macro('宏'),
  plugin('插件'),
  help('帮助');

  const CommandCategory(this.label);

  final String label;
}

class CommandContext {
  const CommandContext({
    this.hasDocument = false,
    this.isTableMode = false,
    this.hasSelection = false,
  });

  final bool hasDocument;
  final bool isTableMode;
  final bool hasSelection;
}

class CommandDefinition {
  const CommandDefinition({
    required this.id,
    required this.title,
    required this.category,
    required this.requirementIds,
    required this.scope,
    required this.defaultBindings,
    this.enablement = CommandEnablement.always,
    this.aliases = const {},
    this.sequences = const {},
  });

  factory CommandDefinition.bindings({
    required String id,
    required String title,
    required CommandCategory category,
    required List<String> requirementIds,
    required CommandScope scope,
    String? windows,
    String? linux,
    String? macos,
    CommandEnablement enablement = CommandEnablement.always,
    Map<HostPlatform, List<String>> aliases = const {},
    Map<HostPlatform, List<List<String>>> sequences = const {},
  }) {
    return CommandDefinition(
      id: id,
      title: title,
      category: category,
      requirementIds: requirementIds,
      scope: scope,
      enablement: enablement,
      aliases: aliases,
      sequences: sequences,
      defaultBindings: {
        HostPlatform.windows: [?windows],
        HostPlatform.linux: [?linux],
        HostPlatform.macos: [?macos],
      },
    );
  }

  final String id;
  final String title;
  final CommandCategory category;
  final List<String> requirementIds;
  final CommandScope scope;
  final Map<HostPlatform, List<String>> defaultBindings;
  final CommandEnablement enablement;
  final Map<HostPlatform, List<String>> aliases;
  final Map<HostPlatform, List<List<String>>> sequences;

  String get executorId => '$id.execute';

  List<String> bindingsFor(HostPlatform platform) =>
      defaultBindings[platform] ?? const [];

  List<String> aliasesFor(HostPlatform platform) =>
      aliases[platform] ?? const [];

  List<List<String>> sequencesFor(HostPlatform platform) =>
      sequences[platform] ?? const [];

  bool isEnabled(CommandContext context) {
    return switch (enablement) {
      CommandEnablement.always => true,
      CommandEnablement.documentOpen => context.hasDocument,
      CommandEnablement.textSelection =>
        context.hasDocument && !context.isTableMode && context.hasSelection,
      CommandEnablement.tableMode => context.hasDocument && context.isTableMode,
    };
  }
}

typedef CommandHandler = FutureOr<void> Function(CommandInvocation invocation);

class CommandInvocation {
  const CommandInvocation({
    required this.command,
    required this.context,
    this.source,
  });

  final CommandDefinition command;
  final CommandContext context;
  final String? source;
}

class CommandRegistry {
  CommandRegistry(Iterable<CommandDefinition> definitions)
    : _definitions = {
        for (final definition in definitions) definition.id: definition,
      } {
    if (_definitions.length != definitions.length) {
      throw ArgumentError('命令 ID 必须唯一');
    }
  }

  final Map<String, CommandDefinition> _definitions;
  final Map<String, CommandHandler> _executors = {};

  List<CommandDefinition> get definitions =>
      _definitions.values.toList(growable: false);

  Iterable<String> get ids => _definitions.keys;

  CommandDefinition definition(String id) {
    final definition = _definitions[id];
    if (definition == null) {
      throw ArgumentError.value(id, 'id', '未注册的命令');
    }
    return definition;
  }

  bool contains(String id) => _definitions.containsKey(id);

  void registerExecutor(String commandId, CommandHandler executor) {
    definition(commandId);
    _executors[commandId] = executor;
  }

  void registerExecutors(Map<String, CommandHandler> executors) {
    for (final entry in executors.entries) {
      registerExecutor(entry.key, entry.value);
    }
  }

  List<String> missingExecutors() {
    return definitions
        .where((definition) => !_executors.containsKey(definition.id))
        .map((definition) => definition.executorId)
        .toList(growable: false);
  }

  Future<void> execute(
    String commandId, {
    CommandContext context = const CommandContext(),
    String? source,
  }) async {
    final command = definition(commandId);
    if (!command.isEnabled(context)) {
      throw StateError('命令当前不可用：$commandId');
    }
    final executor = _executors[commandId];
    if (executor == null) {
      throw StateError('命令缺少执行器：${command.executorId}');
    }
    await executor(
      CommandInvocation(command: command, context: context, source: source),
    );
  }
}
