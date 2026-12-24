import 'package:material_ui/material_ui.dart';

import '../../../model/commands.dart';
import '../../../platform/platform_adapter.dart';
import '../../../theme/editor_theme.dart';

class SettingsDialog extends StatefulWidget {
  const SettingsDialog({
    super.key,
    required this.themeMode,
    required this.wordWrap,
    required this.onThemeModeChanged,
    required this.onWordWrapChanged,
  });

  final ThemeMode themeMode;
  final bool wordWrap;
  final ValueChanged<ThemeMode> onThemeModeChanged;
  final ValueChanged<bool> onWordWrapChanged;

  @override
  State<SettingsDialog> createState() => _SettingsDialogState();
}

class _SettingsDialogState extends State<SettingsDialog> {
  @override
  Widget build(BuildContext context) {
    final tokens = editorTokens(context);
    return AlertDialog(
      title: const Text('设置'),
      content: SizedBox(
        width: 460,
        child: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Text('外观', style: TextStyle(color: tokens.text)),
            Wrap(
              spacing: tokens.gap,
              children: [
                ChoiceChip(
                  label: const Text('跟随系统'),
                  selected: widget.themeMode == ThemeMode.system,
                  onSelected: (_) =>
                      widget.onThemeModeChanged(ThemeMode.system),
                ),
                ChoiceChip(
                  label: const Text('浅色'),
                  selected: widget.themeMode == ThemeMode.light,
                  onSelected: (_) => widget.onThemeModeChanged(ThemeMode.light),
                ),
                ChoiceChip(
                  label: const Text('深色'),
                  selected: widget.themeMode == ThemeMode.dark,
                  onSelected: (_) => widget.onThemeModeChanged(ThemeMode.dark),
                ),
              ],
            ),
            SizedBox(height: tokens.gap * 2),
            SwitchListTile(
              contentPadding: EdgeInsets.zero,
              title: Text('自动换行', style: TextStyle(color: tokens.text)),
              value: widget.wordWrap,
              onChanged: widget.onWordWrapChanged,
            ),
            SizedBox(height: tokens.gap * 2),
            Text(
              '设置框架已建立；完整配置持久化将在后续里程碑接入。',
              style: TextStyle(color: tokens.textDim),
            ),
          ],
        ),
      ),
      actions: [
        TextButton(
          onPressed: () => Navigator.of(context).pop(),
          child: const Text('关闭'),
        ),
      ],
    );
  }
}

class ShortcutsDialog extends StatefulWidget {
  const ShortcutsDialog({
    super.key,
    required this.registry,
    required this.platform,
    required this.context,
  });

  final CommandRegistry registry;
  final HostPlatform platform;
  final CommandContext context;

  @override
  State<ShortcutsDialog> createState() => _ShortcutsDialogState();
}

class _ShortcutsDialogState extends State<ShortcutsDialog> {
  final _searchController = TextEditingController();
  String _query = '';

  @override
  void dispose() {
    _searchController.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final tokens = editorTokens(context);
    final commands = widget.registry.definitions
        .where((command) {
          final query = _query.trim().toLowerCase();
          return query.isEmpty ||
              command.id.toLowerCase().contains(query) ||
              command.title.toLowerCase().contains(query) ||
              command.category.label.contains(query);
        })
        .toList(growable: false);
    return AlertDialog(
      title: Text('快捷键速查（${widget.platform.name}）'),
      content: SizedBox(
        width: 760,
        height: 520,
        child: Column(
          children: [
            TextField(
              controller: _searchController,
              decoration: const InputDecoration(
                labelText: '搜索命令',
                prefixIcon: Icon(Icons.search),
              ),
              onChanged: (value) => setState(() => _query = value),
            ),
            SizedBox(height: tokens.gap * 1.5),
            Expanded(
              child: SingleChildScrollView(
                child: DataTable(
                  columns: const [
                    DataColumn(label: Text('命令')),
                    DataColumn(label: Text('作用域')),
                    DataColumn(label: Text('快捷键')),
                  ],
                  rows: [
                    for (final command in commands)
                      DataRow(
                        cells: [
                          DataCell(Text('${command.title}\n${command.id}')),
                          DataCell(Text(command.scope.name)),
                          DataCell(Text(_bindingText(command))),
                        ],
                      ),
                  ],
                ),
              ),
            ),
          ],
        ),
      ),
      actions: [
        TextButton(
          onPressed: () => Navigator.of(context).pop(),
          child: const Text('关闭'),
        ),
      ],
    );
  }

  String _bindingText(CommandDefinition command) {
    final values = <String>[
      ...command.bindingsFor(widget.platform),
      ...command.aliasesFor(widget.platform).map((value) => '$value（别名）'),
      ...command
          .sequencesFor(widget.platform)
          .map((sequence) => '${sequence.join(' → ')}（序列）'),
    ];
    return values.isEmpty ? '—' : values.join('\n');
  }
}

class CommandPaletteDialog extends StatefulWidget {
  const CommandPaletteDialog({
    super.key,
    required this.registry,
    required this.context,
  });

  final CommandRegistry registry;
  final CommandContext context;

  @override
  State<CommandPaletteDialog> createState() => _CommandPaletteDialogState();
}

class _CommandPaletteDialogState extends State<CommandPaletteDialog> {
  final _controller = TextEditingController();
  String _query = '';

  @override
  void dispose() {
    _controller.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final query = _query.trim().toLowerCase();
    final commands = widget.registry.definitions
        .where((command) => command.isEnabled(widget.context))
        .where(
          (command) =>
              query.isEmpty ||
              command.id.toLowerCase().contains(query) ||
              command.title.toLowerCase().contains(query),
        )
        .toList(growable: false);
    return AlertDialog(
      title: const Text('命令面板'),
      content: SizedBox(
        width: 560,
        height: 420,
        child: Column(
          children: [
            TextField(
              controller: _controller,
              autofocus: true,
              decoration: const InputDecoration(
                labelText: '输入命令名称或 ID',
                prefixIcon: Icon(Icons.terminal),
              ),
              onChanged: (value) => setState(() => _query = value),
            ),
            SizedBox(height: 12),
            Expanded(
              child: ListView.builder(
                itemCount: commands.length,
                itemBuilder: (context, index) {
                  final command = commands[index];
                  return ListTile(
                    title: Text(command.title),
                    subtitle: Text(command.id),
                    onTap: () => Navigator.of(context).pop(command.id),
                  );
                },
              ),
            ),
          ],
        ),
      ),
      actions: [
        TextButton(
          onPressed: () => Navigator.of(context).pop(),
          child: const Text('取消'),
        ),
      ],
    );
  }
}

class OpenFileDialog extends StatefulWidget {
  const OpenFileDialog({super.key});

  @override
  State<OpenFileDialog> createState() => _OpenFileDialogState();
}

class _OpenFileDialogState extends State<OpenFileDialog> {
  final _controller = TextEditingController();

  @override
  void dispose() {
    _controller.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    return AlertDialog(
      title: const Text('打开文档'),
      content: SizedBox(
        width: 520,
        child: TextField(
          controller: _controller,
          autofocus: true,
          decoration: const InputDecoration(
            labelText: '文件路径',
            helperText: '当前外壳使用路径输入；原生文件对话框将在平台适配层接入。',
          ),
          onSubmitted: (value) => Navigator.of(context).pop(value),
        ),
      ),
      actions: [
        TextButton(
          onPressed: () => Navigator.of(context).pop(),
          child: const Text('取消'),
        ),
        FilledButton(
          onPressed: () => Navigator.of(context).pop(_controller.text),
          child: const Text('打开'),
        ),
      ],
    );
  }
}
