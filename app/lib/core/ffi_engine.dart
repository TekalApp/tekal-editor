import 'dart:async';

import 'engine.dart';
import 'errors.dart';
import 'ffi/native_api.dart';
import 'handles.dart';

class FfiEditorEngine implements EditorEngine {
  FfiEditorEngine(this._api);

  final TekalFfiApi _api;
  final Set<int> _openHandles = <int>{};
  bool _disposed = false;

  void _ensureActive() {
    if (_disposed) {
      throw const EngineException(
        code: EngineErrorCode.unavailable,
        message: '引擎已释放',
      );
    }
  }

  void _ensureHandle(DocHandle document) {
    _ensureActive();
    if (!document.isValid || !_openHandles.contains(document.value)) {
      throw EngineException(
        code: EngineErrorCode.invalidHandle,
        message: '文档句柄无效或已关闭：${document.value}',
      );
    }
  }

  @override
  Future<DocHandle> openFile(String path) async {
    _ensureActive();
    final document = await Future<DocHandle>.sync(() => _api.openFile(path));
    _openHandles.add(document.value);
    return document;
  }

  @override
  Future<int> lineCount(DocHandle document) async {
    _ensureHandle(document);
    return Future<int>.sync(() => _api.lineCount(document.value));
  }

  @override
  Future<String> readLine(DocHandle document, int line) async {
    _ensureHandle(document);
    if (line < 0) {
      throw const EngineException(
        code: EngineErrorCode.invalidRange,
        message: '行号不得为负数',
      );
    }
    return Future<String>.sync(() => _api.readLine(document.value, line));
  }

  @override
  Future<void> closeDocument(DocHandle document) async {
    _ensureHandle(document);
    _openHandles.remove(document.value);
    await Future<void>.sync(() => _api.closeDocument(document.value));
  }

  @override
  void dispose() {
    if (_disposed) return;
    _disposed = true;
    for (final handle in _openHandles.toList(growable: false)) {
      try {
        _api.closeDocument(handle);
      } on Object {
        // 释放阶段不掩盖原始错误；进程退出后由操作系统回收原生资源。
      }
    }
    _openHandles.clear();
  }
}
