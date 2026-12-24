import 'package:material_ui/material_ui.dart';

import '../../../theme/editor_theme.dart';
import 'editor_shell_controller.dart';

class EditorContent extends StatelessWidget {
  const EditorContent({super.key, required this.controller});

  final EditorShellController controller;

  @override
  Widget build(BuildContext context) {
    final tokens = editorTokens(context);
    final tab = controller.activeTab;
    return ColoredBox(
      color: tokens.surface,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Container(
            height: 32,
            color: tokens.surfaceAlt,
            padding: EdgeInsets.symmetric(horizontal: tokens.gap * 1.5),
            child: Row(
              children: [
                Text(
                  tab?.title ?? '无文档',
                  style: TextStyle(
                    color: tokens.text,
                    fontWeight: FontWeight.w600,
                  ),
                ),
                const Spacer(),
                Text(
                  tab?.isTableMode == true ? '表格模式' : '文本模式',
                  style: TextStyle(color: tokens.textDim),
                ),
              ],
            ),
          ),
          Expanded(child: _body(context, tab, tokens)),
        ],
      ),
    );
  }

  Widget _body(BuildContext context, EditorTab? tab, EditorThemeTokens tokens) {
    if (tab == null) {
      return Center(
        child: Text('没有打开的文档', style: TextStyle(color: tokens.textDim)),
      );
    }
    if (tab.handle == null) {
      return Center(
        child: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            Icon(Icons.description_outlined, size: 48, color: tokens.textDim),
            SizedBox(height: tokens.gap * 2),
            Text('文档编辑区将在后续里程碑接入', style: TextStyle(color: tokens.textDim)),
            SizedBox(height: tokens.gap),
            Text(
              '使用“文件 → 打开”载入 Rust 引擎文档',
              style: TextStyle(color: tokens.textDim),
            ),
          ],
        ),
      );
    }
    final fontSize = 14.0 * controller.zoomPercent / 100;
    return Scrollbar(
      child: SingleChildScrollView(
        padding: EdgeInsets.all(tokens.gap * 2),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            for (var index = 0; index < tab.previewLines.length; index++)
              Container(
                color: index == 0 ? tokens.currentLine : Colors.transparent,
                padding: EdgeInsets.symmetric(vertical: 2),
                child: Row(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    SizedBox(
                      width: 52,
                      child: Text(
                        '${index + 1}',
                        textAlign: TextAlign.right,
                        style: TextStyle(
                          color: tokens.textDim,
                          fontFamily: 'monospace',
                          fontSize: fontSize,
                        ),
                      ),
                    ),
                    const SizedBox(width: 12),
                    Expanded(
                      child: Text(
                        tab.previewLines[index],
                        softWrap: controller.wordWrap,
                        style: TextStyle(
                          color: tokens.text,
                          fontFamily: 'monospace',
                          fontSize: fontSize,
                          height: 1.35,
                        ),
                      ),
                    ),
                  ],
                ),
              ),
            if (tab.lineCount > tab.previewLines.length)
              Padding(
                padding: EdgeInsets.only(top: tokens.gap * 2, left: 64),
                child: Text(
                  '仅预览前 ${tab.previewLines.length} 行；完整渲染将由虚拟滚动接入。',
                  style: TextStyle(color: tokens.textDim),
                ),
              ),
          ],
        ),
      ),
    );
  }
}
