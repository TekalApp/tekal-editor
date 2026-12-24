import 'dart:async';

import 'package:flutter/foundation.dart';

import '../../core/engine.dart';
import '../../core/handles.dart';
import '../../model/command_catalog.dart';
import '../../model/commands.dart';
import '../../platform/platform_adapter.dart';

class EditorTab {
  const EditorTab({
    required this.id,
    required this.title,
    required this.previewLines,
    this.path,
    this.handle,
    this.lineCount = 0,
    this.isTableMode = false,
    this.isReadOnly = false,
  });

  final int id;
  final String title;
  final String? path;
  final DocHandle? handle;
  final List<String> previewLines;
  final int lineCount;
  final bool isTableMode;
  final bool isReadOnly;

  EditorTab copyWith({
    String? title,
    String? path,
    DocHandle? handle,
    List<String>? previewLines,
    int? lineCount,
    bool? isTableMode,
    bool? isReadOnly,
  }) {
    return EditorTab(
      id: id,
      title: title ?? this.title,
      path: path ?? this.path,
      handle: handle ?? this.handle,
      previewLines: previewLines ?? this.previewLines,
      lineCount: lineCount ?? this.lineCount,
      isTableMode: isTableMode ?? this.isTableMode,
      isReadOnly: isReadOnly ?? this.isReadOnly,
    );
  }
}

class EditorShellController extends ChangeNotifier {
  EditorShellController({
    required this.engine,
    required this.platform,
    String? engineNotice,
  }) : _statusMessage = engineNotice ?? '就绪';

  final EditorEngine engine;
  final HostPlatform platform;
  final List<EditorTab> _tabs = <EditorTab>[];
  int _nextTabId = 1;
  int? _activeTabId;
  bool _showSidebar = true;
  bool _wordWrap = true;
  bool _focusMode = false;
  int _zoomPercent = 100;
  late String _statusMessage;

  List<EditorTab> get tabs => List<EditorTab>.unmodifiable(_tabs);
  int? get activeTabId => _activeTabId;
  EditorTab? get activeTab => _tabById(_activeTabId);
  bool get showSidebar => _showSidebar;
  bool get wordWrap => _wordWrap;
  bool get focusMode => _focusMode;
  int get zoomPercent => _zoomPercent;
  String get statusMessage => _statusMessage;

  CommandContext get commandContext => CommandContext(
    hasDocument: activeTab != null,
    isTableMode: activeTab?.isTableMode ?? false,
    hasSelection: false,
  );

  EditorTab? _tabById(int? id) {
    for (final tab in _tabs) {
      if (tab.id == id) return tab;
    }
    return null;
  }

  void initialize() {
    if (_tabs.isEmpty) {
      newDocument();
    }
  }

  void newDocument() {
    final tab = EditorTab(
      id: _nextTabId++,
      title: '未命名-${_tabs.length + 1}',
      previewLines: const [''],
      lineCount: 1,
    );
    _tabs.add(tab);
    _activeTabId = tab.id;
    _setStatus('已创建新文档');
  }

  Future<bool> openFile(String path) async {
    try {
      final handle = await engine.openFile(path);
      final count = await engine.lineCount(handle);
      final previewLength = count < 80 ? count : 80;
      final preview = <String>[];
      for (var line = 0; line < previewLength; line++) {
        preview.add(await engine.readLine(handle, line));
      }
      if (_disposed) {
        await engine.closeDocument(handle);
        return false;
      }
      final title = path.split(RegExp(r'[/\\]')).last;
      final tab = EditorTab(
        id: _nextTabId++,
        title: title,
        path: path,
        handle: handle,
        previewLines: preview,
        lineCount: count,
      );
      _tabs.add(tab);
      _activeTabId = tab.id;
      _setStatus('已打开 $title（$count 行）');
      return true;
    } on Object catch (error) {
      _setStatus('打开失败：$error');
      return false;
    }
  }

  void selectTab(int id) {
    if (_tabById(id) == null) return;
    _activeTabId = id;
    notifyListeners();
  }

  Future<void> closeTab(int id) async {
    final index = _tabs.indexWhere((tab) => tab.id == id);
    if (index < 0) return;
    final tab = _tabs.removeAt(index);
    if (_activeTabId == id) {
      _activeTabId = _tabs.isEmpty
          ? null
          : _tabs[index < _tabs.length ? index : index - 1].id;
    }
    final handle = tab.handle;
    if (handle != null) {
      try {
        await engine.closeDocument(handle);
      } on Object catch (error) {
        _setStatus('关闭文档失败：$error');
      }
    }
    _setStatus('已关闭 ${tab.title}');
  }

  Future<void> closeActiveTab() async {
    final id = _activeTabId;
    if (id != null) await closeTab(id);
  }

  Future<void> closeAllTabs() async {
    for (final tab in _tabs.toList(growable: false)) {
      await closeTab(tab.id);
    }
  }

  void nextTab() {
    if (_tabs.length < 2) return;
    final index = _tabs.indexWhere((tab) => tab.id == _activeTabId);
    _activeTabId = _tabs[(index + 1) % _tabs.length].id;
    notifyListeners();
  }

  void previousTab() {
    if (_tabs.length < 2) return;
    final index = _tabs.indexWhere((tab) => tab.id == _activeTabId);
    _activeTabId = _tabs[(index - 1 + _tabs.length) % _tabs.length].id;
    notifyListeners();
  }

  void toggleSidebar() {
    _showSidebar = !_showSidebar;
    notifyListeners();
  }

  void toggleWordWrap() {
    _wordWrap = !_wordWrap;
    notifyListeners();
  }

  void toggleFocusMode() {
    _focusMode = !_focusMode;
    notifyListeners();
  }

  void toggleTableMode() {
    final tab = activeTab;
    if (tab == null) return;
    _replaceTab(tab.copyWith(isTableMode: !tab.isTableMode));
    _setStatus(tab.isTableMode ? '已切换到文本模式' : '已切换到表格模式');
  }

  void zoomIn() {
    _zoomPercent = (_zoomPercent + 10).clamp(50, 300);
    notifyListeners();
  }

  void zoomOut() {
    _zoomPercent = (_zoomPercent - 10).clamp(50, 300);
    notifyListeners();
  }

  void resetZoom() {
    _zoomPercent = 100;
    notifyListeners();
  }

  void setStatus(String message) => _setStatus(message);

  void _replaceTab(EditorTab tab) {
    final index = _tabs.indexWhere((candidate) => candidate.id == tab.id);
    if (index >= 0) _tabs[index] = tab;
    notifyListeners();
  }

  void _setStatus(String message) {
    _statusMessage = message;
    notifyListeners();
  }

  bool _disposed = false;

  @override
  void dispose() {
    _disposed = true;
    super.dispose();
  }
}

CommandRegistry createShellCommandRegistry(CommandHandler fallback) {
  final registry = CommandRegistry(commandCatalog);
  for (final command in registry.definitions) {
    registry.registerExecutor(command.id, fallback);
  }
  return registry;
}
