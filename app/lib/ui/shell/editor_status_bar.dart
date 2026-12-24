import 'package:material_ui/material_ui.dart';

import '../../../theme/editor_theme.dart';
import 'editor_shell_controller.dart';

class EditorStatusBar extends StatelessWidget {
  const EditorStatusBar({super.key, required this.controller});

  final EditorShellController controller;

  @override
  Widget build(BuildContext context) {
    final tokens = editorTokens(context);
    final tab = controller.activeTab;
    final items = <String>[
      'Ln 1, Col 1',
      if (tab != null) '${tab.lineCount} 行',
      'UTF-8',
      'LF',
      '空格:4',
      if (tab?.isReadOnly == true) '只读',
      '${controller.zoomPercent}%',
    ];
    return Container(
      constraints: const BoxConstraints(minHeight: 28),
      color: tokens.surfaceAlt,
      padding: EdgeInsets.symmetric(horizontal: tokens.gap * 1.5, vertical: 4),
      child: Wrap(
        spacing: tokens.gap * 2,
        runSpacing: 2,
        crossAxisAlignment: WrapCrossAlignment.center,
        children: [
          for (final item in items)
            Text(item, style: TextStyle(color: tokens.textDim, fontSize: 12)),
          Text(
            controller.statusMessage,
            style: TextStyle(color: tokens.text, fontSize: 12),
          ),
        ],
      ),
    );
  }
}
