import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:tekal_editor/model/command_catalog.dart';
import 'package:tekal_editor/model/commands.dart';
import 'package:tekal_editor/model/shortcuts.dart';
import 'package:tekal_editor/platform/platform_adapter.dart';

class _DocRow {
  const _DocRow(this.id, this.scope, this.bindings, this.requirements);

  final String id;
  final CommandScope scope;
  final Map<HostPlatform, String?> bindings;
  final List<String> requirements;
}

void main() {
  final registry = CommandRegistry(commandCatalog);
  final shortcuts = CommandShortcutRegistry(registry);

  test('注册表与 shortcuts.md 主表逐项一致', () {
    final rows = _readShortcutRows();
    expect(rows, hasLength(61));
    expect(registry.definitions, hasLength(rows.length));

    for (final row in rows) {
      final command = registry.definition(row.id);
      expect(command.scope, row.scope, reason: row.id);
      expect(command.requirementIds, row.requirements, reason: row.id);
      for (final platform in HostPlatform.values) {
        expect(
          command.bindingsFor(platform),
          row.bindings[platform] == null ? isEmpty : [row.bindings[platform]],
          reason: '${row.id}/${platform.name}',
        );
      }
    }
  });

  test('所有需求追溯 ID 都存在于需求矩阵', () {
    final requirementIds = _readRequirementIds();
    for (final command in registry.definitions) {
      for (final requirementId in command.requirementIds) {
        expect(
          requirementIds,
          contains(requirementId),
          reason: '${command.id} -> $requirementId',
        );
      }
    }
  });

  test('各平台同作用域主绑定无冲突', () {
    expect(shortcuts.findConflicts(), isEmpty);
  });

  test('主绑定和别名都能生成激活映射', () {
    for (final platform in HostPlatform.values) {
      final activationMap = shortcuts.activationMap(platform);
      for (final command in registry.definitions) {
        for (final notation in command.bindingsFor(platform)) {
          final spec = const ShortcutParser().parse(notation, platform);
          expect(
            activationMap[spec],
            command.id,
            reason: '$platform $notation',
          );
        }
        for (final notation in command.aliasesFor(platform)) {
          final spec = const ShortcutParser().parse(notation, platform);
          expect(
            activationMap[spec],
            command.id,
            reason: '$platform $notation',
          );
        }
      }
    }
  });

  test('别名与二次按键序列和文档一致', () {
    final aliases = <String, Map<HostPlatform, List<String>>>{
      'edit.redo': const {
        HostPlatform.windows: ['Ctrl+Shift+Z'],
        HostPlatform.linux: ['Ctrl+Shift+Z'],
      },
      'view.zoomIn': const {
        HostPlatform.windows: ['Ctrl+='],
        HostPlatform.linux: ['Ctrl+='],
      },
    };
    final sequences = <String, Map<HostPlatform, List<List<String>>>>{
      'file.saveAll': const {
        HostPlatform.windows: [
          ['Ctrl+K', 'Ctrl+S'],
        ],
        HostPlatform.linux: [
          ['Ctrl+K', 'Ctrl+S'],
        ],
        HostPlatform.macos: [
          ['Cmd+K', 'Cmd+S'],
        ],
      },
      'search.findInFiles': const {
        HostPlatform.windows: [
          ['Ctrl+K', 'Ctrl+F'],
        ],
        HostPlatform.linux: [
          ['Ctrl+K', 'Ctrl+F'],
        ],
        HostPlatform.macos: [
          ['Cmd+K', 'Cmd+F'],
        ],
      },
      'search.replaceInFiles': const {
        HostPlatform.windows: [
          ['Ctrl+K', 'Ctrl+H'],
        ],
        HostPlatform.linux: [
          ['Ctrl+K', 'Ctrl+H'],
        ],
        HostPlatform.macos: [
          ['Cmd+K', 'Cmd+Option+F'],
        ],
      },
      'bookmark.toggle': const {
        HostPlatform.windows: [
          ['Ctrl+K', 'Ctrl+B'],
        ],
        HostPlatform.linux: [
          ['Ctrl+K', 'Ctrl+B'],
        ],
        HostPlatform.macos: [
          ['Cmd+K', 'Cmd+B'],
        ],
      },
      'edit.goto': const {
        HostPlatform.windows: [
          ['Ctrl+K', 'Ctrl+G'],
        ],
        HostPlatform.linux: [
          ['Ctrl+K', 'Ctrl+G'],
        ],
        HostPlatform.macos: [
          ['Cmd+K', 'Cmd+Option+G'],
        ],
      },
      'file.copyPath': const {
        HostPlatform.windows: [
          ['Ctrl+K', 'Ctrl+C'],
        ],
        HostPlatform.linux: [
          ['Ctrl+K', 'Ctrl+C'],
        ],
        HostPlatform.macos: [
          ['Cmd+K', 'Cmd+C'],
        ],
      },
    };

    for (final command in registry.definitions) {
      expect(command.aliases, aliases[command.id] ?? {}, reason: command.id);
      expect(
        command.sequences,
        sequences[command.id] ?? {},
        reason: command.id,
      );
    }
  });

  test('macOS 主修饰键与系统保留组合符合规范', () {
    const reservedMac = {'Cmd+H', 'Cmd+M', 'Cmd+Tab', 'Cmd+Space', 'Ctrl+Tab'};
    const reservedDesktop = {'Ctrl+T', 'Ctrl+Shift+T', 'Ctrl+Shift+N', 'F5'};
    for (final command in registry.definitions) {
      final macBindings = command.bindingsFor(HostPlatform.macos);
      for (final notation in macBindings) {
        expect(notation, isNot(startsWith('Ctrl+')), reason: command.id);
        expect(notation, isNot(contains('Alt')), reason: command.id);
        expect(reservedMac, isNot(contains(notation)), reason: command.id);
      }
      for (final platform in [HostPlatform.windows, HostPlatform.linux]) {
        for (final notation in command.bindingsFor(platform)) {
          expect(
            reservedDesktop,
            isNot(contains(notation)),
            reason: command.id,
          );
        }
      }
    }
  });

  test('快捷键解析器拒绝非法平台修饰键', () {
    const parser = ShortcutParser();
    expect(
      () => parser.parse('Ctrl+S', HostPlatform.macos),
      throwsFormatException,
    );
    expect(
      () => parser.parse('Cmd+S', HostPlatform.linux),
      throwsFormatException,
    );
    expect(
      () => parser.parse('Cmd+Alt+S', HostPlatform.macos),
      throwsFormatException,
    );
  });
}

List<_DocRow> _readShortcutRows() {
  final file = File('../docs/03-design/shortcuts.md');
  final rows = <_DocRow>[];
  for (final line in file.readAsLinesSync()) {
    if (!line.startsWith('| `')) continue;
    final cells = line.substring(1, line.length - 1).split('|');
    final scopeName = cells[1].trim();
    if (!CommandScope.values.any((scope) => scope.name == scopeName)) continue;
    final id = cells[0].replaceAll('`', '').trim();
    String? binding(String value) => value.trim() == '—' ? null : value.trim();
    rows.add(
      _DocRow(id, CommandScope.values.byName(scopeName), {
        HostPlatform.windows: binding(cells[2]),
        HostPlatform.linux: binding(cells[3]),
        HostPlatform.macos: binding(cells[4]),
      }, cells[5].split('、').map((value) => value.trim()).toList()),
    );
  }
  return rows;
}

Set<String> _readRequirementIds() {
  final file = File('../docs/02-requirements/feature-matrix.md');
  return file
      .readAsLinesSync()
      .where((line) => line.startsWith('| ') && line.contains('|'))
      .map((line) => line.substring(1, line.length - 1).split('|').first.trim())
      .where((value) => RegExp(r'^[A-Z]+-\d+$').hasMatch(value))
      .toSet();
}
