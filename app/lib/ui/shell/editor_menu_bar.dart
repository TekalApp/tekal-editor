import 'package:material_ui/material_ui.dart';

import '../../../model/commands.dart';
import '../../../platform/platform_adapter.dart';
import '../../../theme/editor_theme.dart';
import 'editor_shell_config.dart';

class EditorMenuBar extends StatelessWidget {
  const EditorMenuBar({
    super.key,
    required this.registry,
    required this.platform,
    required this.context,
    required this.onCommand,
    required this.onAbout,
  });

  final CommandRegistry registry;
  final HostPlatform platform;
  final CommandContext context;
  final ValueChanged<String> onCommand;
  final VoidCallback onAbout;

  @override
  Widget build(BuildContext buildContext) {
    final tokens = editorTokens(buildContext);
    return SizedBox(
      height: 40,
      child: Container(
        color: tokens.surfaceAlt,
        child: SingleChildScrollView(
          scrollDirection: Axis.horizontal,
          child: MenuBar(
            style: MenuStyle(
              backgroundColor: WidgetStatePropertyAll<Color>(tokens.surfaceAlt),
              surfaceTintColor: WidgetStatePropertyAll<Color>(
                Colors.transparent,
              ),
            ),
            children: [
              for (final menu in EditorShellConfig.menus)
                SubmenuButton(
                  menuChildren: _items(buildContext, menu),
                  child: Padding(
                    padding: EdgeInsets.symmetric(horizontal: tokens.gap * 1.5),
                    child: Text(
                      menu.label,
                      style: TextStyle(color: tokens.text),
                    ),
                  ),
                ),
            ],
          ),
        ),
      ),
    );
  }

  List<Widget> _items(BuildContext context, EditorMenuSpec menu) {
    final tokens = editorTokens(context);
    return [
      for (final id in menu.items)
        if (id == null)
          const Divider(height: 1)
        else if (id == '__about__')
          MenuItemButton(
            onPressed: onAbout,
            child: Text(
              '关于 Tekal Editor',
              style: TextStyle(color: tokens.text),
            ),
          )
        else
          _commandItem(context, id, tokens),
    ];
  }

  Widget _commandItem(
    BuildContext context,
    String id,
    EditorThemeTokens tokens,
  ) {
    final command = registry.definition(id);
    final enabled = command.isEnabled(this.context);
    final bindings = command.bindingsFor(platform);
    return MenuItemButton(
      key: ValueKey('menu-$id'),
      onPressed: enabled ? () => onCommand(id) : null,
      child: Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          Text(command.title, style: TextStyle(color: tokens.text)),
          if (bindings.isNotEmpty) ...[
            const SizedBox(width: 32),
            Text(bindings.first, style: TextStyle(color: tokens.textDim)),
          ],
        ],
      ),
    );
  }
}
