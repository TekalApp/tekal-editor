import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';

import '../platform/platform_adapter.dart';
import 'commands.dart';

enum ShortcutModifier { control, meta, alt, shift }

class ShortcutSpec {
  const ShortcutSpec({
    required this.notation,
    required this.modifiers,
    required this.key,
  });

  final String notation;
  final Set<ShortcutModifier> modifiers;
  final LogicalKeyboardKey key;

  bool get hasPrimaryModifier =>
      modifiers.contains(ShortcutModifier.control) ||
      modifiers.contains(ShortcutModifier.meta);

  SingleActivator toActivator() {
    return SingleActivator(
      key,
      control: modifiers.contains(ShortcutModifier.control),
      meta: modifiers.contains(ShortcutModifier.meta),
      alt: modifiers.contains(ShortcutModifier.alt),
      shift: modifiers.contains(ShortcutModifier.shift),
      includeRepeats: false,
    );
  }

  @override
  bool operator ==(Object other) {
    return other is ShortcutSpec &&
        other.key == key &&
        _setEquals(other.modifiers, modifiers);
  }

  @override
  int get hashCode => Object.hash(key, _setHashCode(modifiers));

  @override
  String toString() => notation;
}

class ShortcutParser {
  const ShortcutParser();

  static const _letterKeys = <String, LogicalKeyboardKey>{
    'A': LogicalKeyboardKey.keyA,
    'B': LogicalKeyboardKey.keyB,
    'C': LogicalKeyboardKey.keyC,
    'D': LogicalKeyboardKey.keyD,
    'E': LogicalKeyboardKey.keyE,
    'F': LogicalKeyboardKey.keyF,
    'G': LogicalKeyboardKey.keyG,
    'H': LogicalKeyboardKey.keyH,
    'I': LogicalKeyboardKey.keyI,
    'J': LogicalKeyboardKey.keyJ,
    'K': LogicalKeyboardKey.keyK,
    'L': LogicalKeyboardKey.keyL,
    'M': LogicalKeyboardKey.keyM,
    'N': LogicalKeyboardKey.keyN,
    'O': LogicalKeyboardKey.keyO,
    'P': LogicalKeyboardKey.keyP,
    'Q': LogicalKeyboardKey.keyQ,
    'R': LogicalKeyboardKey.keyR,
    'S': LogicalKeyboardKey.keyS,
    'T': LogicalKeyboardKey.keyT,
    'U': LogicalKeyboardKey.keyU,
    'V': LogicalKeyboardKey.keyV,
    'W': LogicalKeyboardKey.keyW,
    'X': LogicalKeyboardKey.keyX,
    'Y': LogicalKeyboardKey.keyY,
    'Z': LogicalKeyboardKey.keyZ,
  };

  static const _digitKeys = <String, LogicalKeyboardKey>{
    '0': LogicalKeyboardKey.digit0,
    '1': LogicalKeyboardKey.digit1,
    '2': LogicalKeyboardKey.digit2,
    '3': LogicalKeyboardKey.digit3,
    '4': LogicalKeyboardKey.digit4,
    '5': LogicalKeyboardKey.digit5,
    '6': LogicalKeyboardKey.digit6,
    '7': LogicalKeyboardKey.digit7,
    '8': LogicalKeyboardKey.digit8,
    '9': LogicalKeyboardKey.digit9,
  };

  static const _functionKeys = <String, LogicalKeyboardKey>{
    'F1': LogicalKeyboardKey.f1,
    'F2': LogicalKeyboardKey.f2,
    'F3': LogicalKeyboardKey.f3,
    'F4': LogicalKeyboardKey.f4,
    'F5': LogicalKeyboardKey.f5,
    'F6': LogicalKeyboardKey.f6,
    'F7': LogicalKeyboardKey.f7,
    'F8': LogicalKeyboardKey.f8,
    'F9': LogicalKeyboardKey.f9,
    'F10': LogicalKeyboardKey.f10,
    'F11': LogicalKeyboardKey.f11,
    'F12': LogicalKeyboardKey.f12,
  };

  ShortcutSpec parse(String notation, HostPlatform platform) {
    final parts = notation.split('+');
    if (parts.any((part) => part.isEmpty)) {
      throw FormatException('无效快捷键：$notation');
    }

    final modifiers = <ShortcutModifier>{};
    final isMac = platform == HostPlatform.macos;

    for (var index = 0; index < parts.length - 1; index++) {
      final part = parts[index];
      switch (part) {
        case 'Ctrl':
          if (!isMac && index != 0) {
            throw FormatException('$notation 的 Ctrl 必须位于首位');
          }
          if (isMac && index == 0 && !parts.contains('Cmd')) {
            throw FormatException('$notation 在 macOS 不得把 Ctrl 作为主修饰键');
          }
          modifiers.add(ShortcutModifier.control);
        case 'Cmd':
          if (!isMac) {
            throw FormatException('$notation 在非 macOS 平台不能使用 Cmd');
          }
          if (index != 0) {
            throw FormatException('$notation 的 Cmd 必须位于首位');
          }
          modifiers.add(ShortcutModifier.meta);
        case 'Alt':
          if (isMac) {
            throw FormatException('$notation 在 macOS 必须使用 Option');
          }
          modifiers.add(ShortcutModifier.alt);
        case 'Option':
          if (!isMac) {
            throw FormatException('$notation 在非 macOS 必须使用 Alt');
          }
          modifiers.add(ShortcutModifier.alt);
        case 'Shift':
          modifiers.add(ShortcutModifier.shift);
        default:
          throw FormatException('$notation 含未知修饰键 $part');
      }
    }
    if (modifiers.length != parts.length - 1) {
      throw FormatException('$notation 含重复修饰键');
    }

    final key = _logicalKey(parts.last);
    if (key == null) {
      throw FormatException('$notation 含未知逻辑键 ${parts.last}');
    }
    return ShortcutSpec(notation: notation, modifiers: modifiers, key: key);
  }

  LogicalKeyboardKey? _logicalKey(String name) {
    const namedKeys = <String, LogicalKeyboardKey>{
      'Plus': LogicalKeyboardKey.add,
      'Minus': LogicalKeyboardKey.minus,
      'Up': LogicalKeyboardKey.arrowUp,
      'Down': LogicalKeyboardKey.arrowDown,
      'Left': LogicalKeyboardKey.arrowLeft,
      'Right': LogicalKeyboardKey.arrowRight,
      'Enter': LogicalKeyboardKey.enter,
      'Tab': LogicalKeyboardKey.tab,
      'Esc': LogicalKeyboardKey.escape,
      '=': LogicalKeyboardKey.equal,
      ',': LogicalKeyboardKey.comma,
      r'\': LogicalKeyboardKey.backslash,
      '/': LogicalKeyboardKey.slash,
    };
    if (namedKeys[name] case final key?) return key;
    if (_functionKeys[name] case final key?) return key;
    if (_letterKeys[name] case final key?) return key;
    if (_digitKeys[name] case final key?) return key;
    return null;
  }
}

class ShortcutBinding {
  const ShortcutBinding({
    required this.command,
    required this.platform,
    required this.scope,
    required this.spec,
    required this.kind,
  });

  final CommandDefinition command;
  final HostPlatform platform;
  final CommandScope scope;
  final ShortcutSpec spec;
  final ShortcutBindingKind kind;
}

enum ShortcutBindingKind { primary, alias }

class CommandShortcutRegistry {
  CommandShortcutRegistry(
    this.commands, {
    this.parser = const ShortcutParser(),
  });

  final CommandRegistry commands;
  final ShortcutParser parser;

  List<ShortcutBinding> bindingsFor(HostPlatform platform) {
    return [
      for (final command in commands.definitions)
        for (final notation in command.bindingsFor(platform))
          ShortcutBinding(
            command: command,
            platform: platform,
            scope: command.scope,
            spec: parser.parse(notation, platform),
            kind: ShortcutBindingKind.primary,
          ),
      for (final command in commands.definitions)
        for (final notation in command.aliasesFor(platform))
          ShortcutBinding(
            command: command,
            platform: platform,
            scope: command.scope,
            spec: parser.parse(notation, platform),
            kind: ShortcutBindingKind.alias,
          ),
    ];
  }

  Map<ShortcutSpec, String> activationMap(HostPlatform platform) {
    final result = <ShortcutSpec, String>{};
    for (final binding in bindingsFor(platform)) {
      final existing = result[binding.spec];
      if (existing != null && existing != binding.command.id) {
        throw StateError('快捷键冲突：$platform ${binding.spec}');
      }
      result[binding.spec] = binding.command.id;
    }
    return result;
  }

  List<ShortcutConflict> findConflicts() {
    final conflicts = <ShortcutConflict>[];
    for (final platform in HostPlatform.values) {
      final seen = <String, Map<(CommandScope, ShortcutSpec), String>>{};
      for (final binding in bindingsFor(platform)) {
        if (binding.kind != ShortcutBindingKind.primary) continue;
        final key = (binding.scope, binding.spec);
        final previous = seen.putIfAbsent(platform.name, () => {})[key];
        if (previous != null && previous != binding.command.id) {
          conflicts.add(
            ShortcutConflict(
              platform: platform,
              scope: binding.scope,
              spec: binding.spec,
              firstCommandId: previous,
              secondCommandId: binding.command.id,
            ),
          );
        } else {
          seen[platform.name]![key] = binding.command.id;
        }
      }
    }
    return conflicts;
  }
}

class ShortcutConflict {
  const ShortcutConflict({
    required this.platform,
    required this.scope,
    required this.spec,
    required this.firstCommandId,
    required this.secondCommandId,
  });

  final HostPlatform platform;
  final CommandScope scope;
  final ShortcutSpec spec;
  final String firstCommandId;
  final String secondCommandId;
}

bool _setEquals<T>(Set<T> left, Set<T> right) {
  return left.length == right.length && left.containsAll(right);
}

int _setHashCode<T>(Set<T> values) {
  var hash = 0;
  for (final value in values) {
    hash ^= value.hashCode;
  }
  return hash;
}
