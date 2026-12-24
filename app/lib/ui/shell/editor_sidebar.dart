import 'package:material_ui/material_ui.dart';

import '../../../theme/editor_theme.dart';
import 'editor_shell_config.dart';
import 'editor_shell_controller.dart';

class EditorSidebar extends StatelessWidget {
  const EditorSidebar({
    super.key,
    required this.controller,
    required this.onToggle,
    required this.onCommand,
  });

  final EditorShellController controller;
  final VoidCallback onToggle;
  final ValueChanged<String> onCommand;

  @override
  Widget build(BuildContext context) {
    final tokens = editorTokens(context);
    return Material(
      color: tokens.surfaceAlt,
      child: SizedBox(
        width: 240,
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Container(
              height: 36,
              color: tokens.surface,
              padding: EdgeInsets.symmetric(horizontal: tokens.gap * 1.5),
              child: Row(
                children: [
                  Expanded(
                    child: Text('面板栈', style: TextStyle(color: tokens.text)),
                  ),
                  IconButton(
                    tooltip: '隐藏侧边面板',
                    onPressed: onToggle,
                    icon: Icon(Icons.chevron_left, color: tokens.textDim),
                  ),
                ],
              ),
            ),
            Expanded(
              child: ListView(
                children: [
                  for (final panel in EditorShellConfig.sidebarPanels)
                    ExpansionTile(
                      title: Text(panel, style: TextStyle(color: tokens.text)),
                      initiallyExpanded: panel == '书签',
                      children: [
                        if (panel == '书签')
                          for (final id in EditorShellConfig.bookmarkCommandIds)
                            ListTile(
                              dense: true,
                              title: Text(
                                _bookmarkLabel(id),
                                style: TextStyle(color: tokens.textDim),
                              ),
                              onTap: () => onCommand(id),
                            )
                        else
                          Padding(
                            padding: EdgeInsets.all(tokens.gap * 1.5),
                            child: Text(
                              '将在后续里程碑接入$panel数据。',
                              style: TextStyle(color: tokens.textDim),
                            ),
                          ),
                      ],
                    ),
                ],
              ),
            ),
          ],
        ),
      ),
    );
  }

  String _bookmarkLabel(String id) => switch (id) {
    'bookmark.toggle' => '切换书签',
    'bookmark.next' => '下一个书签',
    'bookmark.prev' => '上一个书签',
    _ => id,
  };
}
