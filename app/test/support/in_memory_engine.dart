import 'dart:async';

import 'package:tekal_editor/core/engine.dart';
import 'package:tekal_editor/core/errors.dart';
import 'package:tekal_editor/core/handles.dart';

class InMemoryEditorEngine implements EditorEngine {
  InMemoryEditorEngine({Map<String, List<String>> fixtures = const {}})
    : _fixtures = Map<String, List<String>>.from(fixtures);

  final Map<String, List<String>> _fixtures;
  final Map<int, List<String>> _documents = <int, List<String>>{};
  final Set<int> _closedHandles = <int>{};
  int _nextHandle = 1;

  @override
  Future<DocHandle> openFile(String path) async {
    final lines = _fixtures[path];
    if (lines == null) {
      throw EngineException(
        code: EngineErrorCode.io,
        message: '测试引擎没有路径 $path 的预置内容',
      );
    }
    final handle = DocHandle(_nextHandle++);
    _documents[handle.value] = List<String>.of(lines);
    return handle;
  }

  @override
  Future<int> lineCount(DocHandle document) async {
    return _lines(document).length;
  }

  @override
  Future<String> readLine(DocHandle document, int line) async {
    final lines = _lines(document);
    if (line < 0 || line >= lines.length) {
      throw const EngineException(
        code: EngineErrorCode.invalidRange,
        message: '行号越界',
      );
    }
    return lines[line];
  }

  @override
  Future<void> closeDocument(DocHandle document) async {
    _lines(document);
    _documents.remove(document.value);
    _closedHandles.add(document.value);
  }

  List<String> _lines(DocHandle document) {
    final lines = _documents[document.value];
    if (lines == null) {
      throw EngineException(
        code: EngineErrorCode.invalidHandle,
        message: '测试文档句柄无效或已关闭',
      );
    }
    return lines;
  }

  bool wasClosed(DocHandle document) => _closedHandles.contains(document.value);

  @override
  void dispose() {
    _documents.clear();
  }
}
