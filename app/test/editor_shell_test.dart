import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:tekal_editor/model/command_catalog.dart';
import 'package:tekal_editor/model/commands.dart';
import 'package:tekal_editor/platform/platform_adapter.dart';
import 'package:tekal_editor/theme/editor_theme.dart';
import 'package:tekal_editor/ui/dialogs/editor_dialogs.dart';
import 'package:tekal_editor/ui/shell/editor_shell.dart';
import 'package:tekal_editor/ui/shell/editor_sidebar.dart';

import 'support/in_memory_engine.dart';

void main() {
  testWidgets('主窗口包含菜单、工具栏、标签页、侧栏和状态栏', (tester) async {
    await tester.binding.setSurfaceSize(const Size(1280, 800));
    addTearDown(() => tester.binding.setSurfaceSize(null));
    await tester.pumpWidget(_app());
    await tester.pumpAndSettle();

    expect(find.text('文件'), findsOneWidget);
    expect(find.text('编辑'), findsOneWidget);
    expect(find.text('帮助'), findsOneWidget);
    expect(find.byKey(const ValueKey('toolbar-file.open')), findsOneWidget);
    expect(find.byKey(const ValueKey('tab-1')), findsOneWidget);
    expect(find.byType(EditorSidebar), findsOneWidget);
    expect(find.text('Ln 1, Col 1'), findsOneWidget);
    expect(find.text('已创建新文档'), findsOneWidget);
  });

  testWidgets('新建和关闭标签页会更新界面', (tester) async {
    await tester.pumpWidget(_app());
    await tester.pumpAndSettle();

    await tester.tap(find.byKey(const ValueKey('new-tab')));
    await tester.pumpAndSettle();
    expect(find.byKey(const ValueKey('tab-2')), findsOneWidget);
    expect(find.text('未命名-2'), findsWidgets);

    final closeButtons = find.descendant(
      of: find.byKey(const ValueKey('tab-2')),
      matching: find.byIcon(Icons.close),
    );
    await tester.tap(closeButtons);
    await tester.pumpAndSettle();
    expect(find.text('未命名-2'), findsNothing);
    expect(find.text('未命名-1'), findsWidgets);
  });

  testWidgets('打开命令通过注入引擎读取文档预览', (tester) async {
    final engine = InMemoryEditorEngine(
      fixtures: {
        '/test/sample.txt': ['alpha', 'beta', 'gamma'],
      },
    );
    await tester.pumpWidget(_app(engine: engine));
    await tester.pumpAndSettle();

    await tester.tap(find.byKey(const ValueKey('toolbar-file.open')));
    await tester.pumpAndSettle();
    expect(find.text('打开文档'), findsOneWidget);

    await tester.enterText(find.byType(TextField), '/test/sample.txt');
    await tester.tap(find.text('打开'));
    await tester.pumpAndSettle();

    expect(find.text('sample.txt'), findsWidgets);
    expect(find.text('alpha'), findsOneWidget);
    expect(find.text('beta'), findsOneWidget);
    expect(find.text('已打开 sample.txt（3 行）'), findsOneWidget);
  });

  testWidgets('快捷键从注册表切换侧边面板', (tester) async {
    await tester.binding.setSurfaceSize(const Size(1280, 800));
    addTearDown(() => tester.binding.setSurfaceSize(null));
    await tester.pumpWidget(_app());
    await tester.pumpAndSettle();
    expect(find.byType(EditorSidebar), findsOneWidget);

    await tester.sendKeyDownEvent(LogicalKeyboardKey.controlLeft);
    await tester.sendKeyEvent(LogicalKeyboardKey.keyB);
    await tester.sendKeyUpEvent(LogicalKeyboardKey.controlLeft);
    await tester.pumpAndSettle();

    expect(find.byType(EditorSidebar), findsNothing);
  });

  testWidgets('设置与关于入口可打开', (tester) async {
    await tester.pumpWidget(_app());
    await tester.pumpAndSettle();

    await tester.tap(find.text('工具'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('设置'));
    await tester.pumpAndSettle();
    expect(find.text('自动换行'), findsOneWidget);
    await tester.tap(find.text('关闭'));
    await tester.pumpAndSettle();

    await tester.tap(find.text('帮助'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('关于 Tekal Editor'));
    await tester.pumpAndSettle();
    expect(find.text('Tekal Editor'), findsWidgets);
  });

  testWidgets('窄窗口隐藏侧栏且不产生布局异常', (tester) async {
    await tester.binding.setSurfaceSize(const Size(800, 600));
    addTearDown(() => tester.binding.setSurfaceSize(null));

    await tester.pumpWidget(_app());
    await tester.pumpAndSettle();

    expect(find.byType(EditorSidebar), findsNothing);
    expect(tester.takeException(), isNull);
  });

  testWidgets('快捷键速查表由注册表生成 61 行', (tester) async {
    final registry = CommandRegistry(commandCatalog);
    await tester.pumpWidget(
      MaterialApp(
        theme: buildEditorTheme(Brightness.light),
        home: Scaffold(
          body: ShortcutsDialog(
            registry: registry,
            platform: HostPlatform.linux,
            context: const CommandContext(hasDocument: true),
          ),
        ),
      ),
    );
    await tester.pumpAndSettle();

    final table = tester.widget<DataTable>(find.byType(DataTable));
    expect(table.rows, hasLength(61));
  });
}

Widget _app({InMemoryEditorEngine? engine}) {
  return MaterialApp(
    title: 'Tekal Editor',
    theme: buildEditorTheme(Brightness.light),
    home: EditorShell(
      engine: engine ?? InMemoryEditorEngine(),
      platform: HostPlatform.linux,
    ),
  );
}
