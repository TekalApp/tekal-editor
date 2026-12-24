import 'package:flutter_test/flutter_test.dart';
import 'package:tekal_editor/model/command_catalog.dart';
import 'package:tekal_editor/model/commands.dart';
import 'package:tekal_editor/ui/shell/editor_shell_config.dart';

void main() {
  test('命令目录恰好包含 61 条唯一命令', () {
    final registry = CommandRegistry(commandCatalog);
    final ids = registry.definitions.map((command) => command.id).toList();

    expect(ids, hasLength(61));
    expect(ids.toSet(), hasLength(61));
    expect(registry.missingExecutors(), hasLength(61));
  });

  test('命令 ID 只使用允许的域与动作格式', () {
    const domains = {
      'file',
      'edit',
      'search',
      'view',
      'convert',
      'insert',
      'bookmark',
      'csv',
      'window',
      'tools',
      'macro',
      'plugin',
      'help',
    };
    final idPattern = RegExp(r'^[a-z][a-zA-Z0-9]*$');
    for (final command in commandCatalog) {
      final parts = command.id.split('.');
      expect(parts, hasLength(2), reason: command.id);
      expect(domains, contains(parts.first), reason: command.id);
      expect(idPattern.hasMatch(parts.last), isTrue, reason: command.id);
      expect(command.category.name, parts.first, reason: command.id);
      expect(command.title, isNotEmpty, reason: command.id);
      expect(command.requirementIds, isNotEmpty, reason: command.id);
    }
  });

  test('注册执行器后可以派发命令', () async {
    final registry = CommandRegistry(commandCatalog);
    String? executed;
    registry.registerExecutor('file.save', (_) => executed = 'file.save');

    expect(registry.missingExecutors(), hasLength(60));
    await registry.execute(
      'file.save',
      context: const CommandContext(hasDocument: true),
    );

    expect(executed, 'file.save');
  });

  test('缺失执行器与禁用命令会明确失败', () async {
    final registry = CommandRegistry(commandCatalog);
    await expectLater(
      registry.execute('file.save'),
      throwsA(isA<StateError>()),
    );

    registry.registerExecutor('file.save', (_) {});
    await expectLater(
      registry.execute('file.save'),
      throwsA(isA<StateError>()),
    );
  });

  test('菜单和工具栏只引用已注册命令', () {
    final registry = CommandRegistry(commandCatalog);
    expect(() => validateShellConfig(registry), returnsNormally);
  });
}
