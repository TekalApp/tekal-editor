import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../core/engine.dart';
import '../../model/commands.dart';
import '../../model/shortcuts.dart';
import '../../platform/platform_adapter.dart';
import '../../theme/editor_theme.dart';
import '../dialogs/editor_dialogs.dart';
import 'document_tab_strip.dart';
import 'editor_content.dart';
import 'editor_menu_bar.dart';
import 'editor_shell_config.dart';
import 'editor_shell_controller.dart';
import 'editor_sidebar.dart';
import 'editor_status_bar.dart';
import 'editor_toolbar.dart';

class EditorShell extends StatefulWidget {
  const EditorShell({
    super.key,
    required this.engine,
    required this.platform,
    this.engineNotice,
    this.themeMode = ThemeMode.system,
    this.onThemeModeChanged,
  });

  final EditorEngine engine;
  final HostPlatform platform;
  final String? engineNotice;
  final ThemeMode themeMode;
  final ValueChanged<ThemeMode>? onThemeModeChanged;

  @override
  State<EditorShell> createState() => _EditorShellState();
}

class _EditorShellState extends State<EditorShell> {
  late final EditorShellController _controller;
  late final CommandRegistry _registry;

  @override
  void initState() {
    super.initState();
    _controller = EditorShellController(
      engine: widget.engine,
      platform: widget.platform,
      engineNotice: widget.engineNotice,
    );
    _registry = createShellCommandRegistry(_execute);
    validateShellConfig(_registry);
    _controller.initialize();
  }

  @override
  void dispose() {
    _controller.dispose();
    super.dispose();
  }

  Future<void> _execute(CommandInvocation invocation) async {
    final id = invocation.command.id;
    switch (id) {
      case 'file.new':
        _controller.newDocument();
      case 'file.open':
        final path = await showDialog<String>(
          context: context,
          builder: (_) => const OpenFileDialog(),
        );
        if (path != null && path.trim().isNotEmpty && mounted) {
          await _controller.openFile(path.trim());
        }
      case 'file.close':
        await _controller.closeActiveTab();
      case 'file.closeAll':
        await _controller.closeAllTabs();
      case 'window.nextTab':
        _controller.nextTab();
      case 'window.prevTab':
        _controller.previousTab();
      case 'view.toggleSidebar':
        _controller.toggleSidebar();
      case 'view.toggleWordWrap':
        _controller.toggleWordWrap();
      case 'view.focusMode':
        _controller.toggleFocusMode();
      case 'view.zoomIn':
        _controller.zoomIn();
      case 'view.zoomOut':
        _controller.zoomOut();
      case 'view.zoomReset':
        _controller.resetZoom();
      case 'csv.toggleMode':
        _controller.toggleTableMode();
      case 'tools.settings':
        await _showSettings();
      case 'tools.commandPalette':
        await _showCommandPalette();
      case 'help.shortcuts':
        await _showShortcuts();
      default:
        _controller.setStatus('已触发：${invocation.command.title}（外壳骨架）');
    }
  }

  void _runCommand(String id) {
    unawaited(_executeById(id));
  }

  Future<void> _executeById(String id) async {
    try {
      await _registry.execute(
        id,
        context: _controller.commandContext,
        source: 'ui',
      );
    } on Object catch (error) {
      if (mounted) _controller.setStatus('命令失败：$error');
    }
  }

  Future<void> _showSettings() async {
    await showDialog<void>(
      context: context,
      builder: (dialogContext) => SettingsDialog(
        themeMode: widget.themeMode,
        wordWrap: _controller.wordWrap,
        onThemeModeChanged: widget.onThemeModeChanged ?? (_) {},
        onWordWrapChanged: (value) {
          if (_controller.wordWrap != value) _controller.toggleWordWrap();
        },
      ),
    );
  }

  Future<void> _showShortcuts() async {
    await showDialog<void>(
      context: context,
      builder: (_) => ShortcutsDialog(
        registry: _registry,
        platform: widget.platform,
        context: _controller.commandContext,
      ),
    );
  }

  Future<void> _showCommandPalette() async {
    final commandId = await showDialog<String>(
      context: context,
      builder: (_) => CommandPaletteDialog(
        registry: _registry,
        context: _controller.commandContext,
      ),
    );
    if (commandId != null && mounted) {
      await _executeById(commandId);
    }
  }

  void _showAbout() {
    showAboutDialog(
      context: context,
      applicationName: 'Tekal Editor',
      applicationVersion: '0.1.0',
      applicationLegalese: 'Rust 核心引擎 + Flutter 统一界面',
    );
  }

  Map<ShortcutActivator, VoidCallback> _shortcutBindings() {
    final shortcuts = CommandShortcutRegistry(_registry);
    final bindings = shortcuts.activationMap(widget.platform);
    return {
      for (final entry in bindings.entries)
        if (_registry
            .definition(entry.value)
            .isEnabled(_controller.commandContext))
          entry.key.toActivator(): () => _runCommand(entry.value),
    };
  }

  @override
  Widget build(BuildContext context) {
    return CallbackShortcuts(
      bindings: _shortcutBindings(),
      child: Focus(
        autofocus: true,
        child: ListenableBuilder(
          listenable: _controller,
          builder: (context, _) => _buildContent(context),
        ),
      ),
    );
  }

  Widget _buildContent(BuildContext context) {
    final tokens = editorTokens(context);
    return ColoredBox(
      color: tokens.surface,
      child: LayoutBuilder(
        builder: (context, constraints) {
          final showSidebar =
              _controller.showSidebar && constraints.maxWidth >= 900;
          return Column(
            children: [
              EditorMenuBar(
                registry: _registry,
                platform: widget.platform,
                context: _controller.commandContext,
                onCommand: _runCommand,
                onAbout: _showAbout,
              ),
              EditorToolbar(
                registry: _registry,
                platform: widget.platform,
                context: _controller.commandContext,
                onCommand: _runCommand,
              ),
              DocumentTabStrip(
                controller: _controller,
                onNew: () => _runCommand('file.new'),
                onClose: (id) => unawaited(_controller.closeTab(id)),
              ),
              Expanded(
                child: Row(
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: [
                    if (showSidebar)
                      EditorSidebar(
                        controller: _controller,
                        onToggle: () => _runCommand('view.toggleSidebar'),
                        onCommand: _runCommand,
                      ),
                    Expanded(child: EditorContent(controller: _controller)),
                  ],
                ),
              ),
              EditorStatusBar(controller: _controller),
            ],
          );
        },
      ),
    );
  }
}
