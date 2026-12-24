import 'package:material_ui/material_ui.dart';

import '../../../theme/editor_theme.dart';
import 'editor_shell_controller.dart';

class DocumentTabStrip extends StatelessWidget {
  const DocumentTabStrip({
    super.key,
    required this.controller,
    required this.onNew,
    required this.onClose,
  });

  final EditorShellController controller;
  final VoidCallback onNew;
  final ValueChanged<int> onClose;

  @override
  Widget build(BuildContext context) {
    final tokens = editorTokens(context);
    return Container(
      height: 38,
      color: tokens.surfaceAlt,
      child: Row(
        children: [
          Expanded(
            child: SingleChildScrollView(
              scrollDirection: Axis.horizontal,
              child: Row(
                children: [
                  for (final tab in controller.tabs) _tab(context, tab, tokens),
                ],
              ),
            ),
          ),
          IconButton(
            key: const ValueKey('new-tab'),
            tooltip: '新建标签页',
            onPressed: onNew,
            icon: Icon(Icons.add, color: tokens.text),
          ),
        ],
      ),
    );
  }

  Widget _tab(BuildContext context, EditorTab tab, EditorThemeTokens tokens) {
    final selected = controller.activeTabId == tab.id;
    return Material(
      color: selected ? tokens.surface : tokens.surfaceAlt,
      child: InkWell(
        key: ValueKey('tab-${tab.id}'),
        onTap: () => controller.selectTab(tab.id),
        child: Container(
          constraints: const BoxConstraints(maxWidth: 220),
          padding: EdgeInsets.symmetric(horizontal: tokens.gap * 1.5),
          decoration: BoxDecoration(
            border: Border(
              right: BorderSide(color: tokens.border),
              bottom: BorderSide(
                color: selected ? tokens.accent : Colors.transparent,
                width: 2,
              ),
            ),
          ),
          child: Row(
            children: [
              Icon(
                tab.isTableMode
                    ? Icons.table_chart_outlined
                    : Icons.description_outlined,
                size: 16,
                color: tokens.textDim,
              ),
              const SizedBox(width: 6),
              Flexible(
                child: Text(
                  tab.title,
                  overflow: TextOverflow.ellipsis,
                  style: TextStyle(color: tokens.text),
                ),
              ),
              IconButton(
                tooltip: '关闭 ${tab.title}',
                padding: EdgeInsets.zero,
                constraints: const BoxConstraints(minWidth: 28, minHeight: 28),
                onPressed: () => onClose(tab.id),
                icon: Icon(Icons.close, size: 15, color: tokens.textDim),
              ),
            ],
          ),
        ),
      ),
    );
  }
}
