import 'package:material_ui/material_ui.dart';

import '../../../model/commands.dart';
import '../../../platform/platform_adapter.dart';
import '../../../theme/editor_theme.dart';
import 'editor_shell_config.dart';

class EditorToolbar extends StatelessWidget {
  const EditorToolbar({
    super.key,
    required this.registry,
    required this.platform,
    required this.context,
    required this.onCommand,
  });

  final CommandRegistry registry;
  final HostPlatform platform;
  final CommandContext context;
  final ValueChanged<String> onCommand;

  @override
  Widget build(BuildContext buildContext) {
    final tokens = editorTokens(buildContext);
    return Container(
      height: 44,
      color: tokens.surface,
      child: SingleChildScrollView(
        scrollDirection: Axis.horizontal,
        child: Row(
          children: [
            for (final id in EditorShellConfig.toolbarCommandIds)
              if (id == null)
                VerticalDivider(width: 1, color: tokens.border)
              else
                _toolbarButton(buildContext, id, tokens),
          ],
        ),
      ),
    );
  }

  Widget _toolbarButton(
    BuildContext context,
    String id,
    EditorThemeTokens tokens,
  ) {
    final command = registry.definition(id);
    final enabled = command.isEnabled(this.context);
    final bindings = command.bindingsFor(platform);
    final tooltip = bindings.isEmpty
        ? command.title
        : '${command.title}（${bindings.first}）';
    return IconButton(
      key: ValueKey('toolbar-$id'),
      tooltip: tooltip,
      onPressed: enabled ? () => onCommand(id) : null,
      icon: Icon(_iconFor(id), color: enabled ? tokens.text : tokens.textDim),
    );
  }

  IconData _iconFor(String id) {
    return switch (id) {
      'file.new' => Icons.note_add_outlined,
      'file.open' => Icons.folder_open_outlined,
      'file.save' => Icons.save_outlined,
      'file.saveAll' => Icons.save_outlined,
      'edit.undo' => Icons.undo,
      'edit.redo' => Icons.redo,
      'search.find' => Icons.search,
      'search.replace' => Icons.find_replace,
      'view.toggleSidebar' => Icons.view_sidebar_outlined,
      _ => Icons.circle_outlined,
    };
  }
}
