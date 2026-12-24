import '../../model/commands.dart';

class EditorMenuSpec {
  const EditorMenuSpec(this.label, this.items);

  final String label;
  final List<String?> items;
}

class EditorShellConfig {
  const EditorShellConfig();

  static const menus = <EditorMenuSpec>[
    EditorMenuSpec('文件', [
      'file.new',
      'file.open',
      'file.openRecent',
      'file.quickOpen',
      null,
      'file.save',
      'file.saveAs',
      'file.saveAll',
      null,
      'file.close',
      'file.closeAll',
      'file.reload',
      'file.print',
      'file.copyPath',
      null,
      'file.quit',
    ]),
    EditorMenuSpec('编辑', [
      'edit.undo',
      'edit.redo',
      null,
      'edit.cut',
      'edit.copy',
      'edit.paste',
      'edit.selectAll',
      null,
      'edit.goto',
      'edit.indent',
      'edit.unindent',
      'edit.moveLineUp',
      'edit.moveLineDown',
      'edit.duplicateLine',
      'edit.deleteLine',
      null,
      'convert.comment',
      'convert.uncomment',
      'insert.dateTime',
      'insert.specialChar',
    ]),
    EditorMenuSpec('搜索', [
      'search.find',
      'search.replace',
      'search.findNext',
      'search.findPrev',
      null,
      'search.findInFiles',
      'search.replaceInFiles',
    ]),
    EditorMenuSpec('视图', [
      'view.toggleWordWrap',
      'view.toggleMinimap',
      'view.toggleSidebar',
      null,
      'view.zoomIn',
      'view.zoomOut',
      'view.zoomReset',
      null,
      'view.fullscreen',
      'view.focusMode',
    ]),
    EditorMenuSpec('表格', [
      'csv.toggleMode',
      null,
      'csv.nextCell',
      'csv.prevCell',
      'csv.editCell',
    ]),
    EditorMenuSpec('工具', ['tools.commandPalette', 'tools.settings']),
    EditorMenuSpec('窗口', [
      'window.nextTab',
      'window.prevTab',
      null,
      'window.splitHorizontal',
      'window.splitVertical',
      'window.closePane',
    ]),
    EditorMenuSpec('帮助', ['help.shortcuts', '__about__']),
  ];

  static const toolbarCommandIds = <String?>[
    'file.new',
    'file.open',
    'file.save',
    'file.saveAll',
    null,
    'edit.undo',
    'edit.redo',
    null,
    'search.find',
    'search.replace',
    null,
    'view.toggleSidebar',
  ];

  static const bookmarkCommandIds = <String>[
    'bookmark.toggle',
    'bookmark.next',
    'bookmark.prev',
  ];

  static const sidebarPanels = <String>['搜索结果', '大纲', '书签', '标记', '片段'];
}

void validateShellConfig(CommandRegistry registry) {
  final ids = <String>{...registry.ids, '__about__'};
  for (final menu in EditorShellConfig.menus) {
    for (final id in menu.items) {
      if (id != null && !ids.contains(id)) {
        throw StateError('菜单引用了未注册命令：$id');
      }
    }
  }
  for (final id in EditorShellConfig.toolbarCommandIds) {
    if (id != null && !registry.ids.contains(id)) {
      throw StateError('工具栏引用了未注册命令：$id');
    }
  }
  for (final id in EditorShellConfig.bookmarkCommandIds) {
    if (!registry.ids.contains(id)) {
      throw StateError('面板引用了未注册命令：$id');
    }
  }
}
