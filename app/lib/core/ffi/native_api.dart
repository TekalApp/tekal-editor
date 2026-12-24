import 'dart:convert';
import 'dart:ffi';

import 'package:ffi/ffi.dart';

import '../errors.dart';
import '../handles.dart';

abstract class TekalFfiApi {
  DocHandle openFile(String path);

  int lineCount(int handle);

  String readLine(int handle, int line);

  void closeDocument(int handle);
}

class NativeTekalFfiApi implements TekalFfiApi {
  NativeTekalFfiApi(DynamicLibrary library)
    : _docOpen = library
          .lookupFunction<
            Uint64 Function(Pointer<Uint8>),
            int Function(Pointer<Uint8>)
          >('tekal_doc_open'),
      _docClose = library
          .lookupFunction<Void Function(Uint64), void Function(int)>(
            'tekal_doc_close',
          ),
      _docLineCount = library
          .lookupFunction<Uint64 Function(Uint64), int Function(int)>(
            'tekal_doc_line_count',
          ),
      _docLineText = library
          .lookupFunction<
            Pointer<Uint8> Function(Uint64, Uint32, Pointer<Size>),
            Pointer<Uint8> Function(int, int, Pointer<Size>)
          >('tekal_doc_line_text'),
      _stringFree = library
          .lookupFunction<
            Void Function(Pointer<Uint8>, Size),
            void Function(Pointer<Uint8>, int)
          >('tekal_string_free'),
      _lastError = library
          .lookupFunction<
            Pointer<Uint8> Function(Pointer<Size>),
            Pointer<Uint8> Function(Pointer<Size>)
          >('tekal_last_error');

  final int Function(Pointer<Uint8>) _docOpen;
  final void Function(int) _docClose;
  final int Function(int) _docLineCount;
  final Pointer<Uint8> Function(int, int, Pointer<Size>) _docLineText;
  final void Function(Pointer<Uint8>, int) _stringFree;
  final Pointer<Uint8> Function(Pointer<Size>) _lastError;

  @override
  DocHandle openFile(String path) {
    final pointer = path.toNativeUtf8();
    try {
      final handle = _docOpen(pointer.cast<Uint8>());
      if (handle == 0) {
        throw _errorForFailure('打开文档失败');
      }
      return DocHandle(handle);
    } finally {
      malloc.free(pointer);
    }
  }

  @override
  int lineCount(int handle) {
    final count = _docLineCount(handle);
    if (count == 0) {
      final message = _readLastError();
      if (message.isNotEmpty) {
        throw _errorForFailure('读取行数失败', message);
      }
    }
    return count;
  }

  @override
  String readLine(int handle, int line) {
    final length = calloc<Size>();
    Pointer<Uint8> pointer;
    try {
      pointer = _docLineText(handle, line, length);
      if (pointer == nullptr) {
        final message = _readLastError();
        if (message.isNotEmpty) {
          throw _errorForFailure('读取行失败', message);
        }
        return '';
      }
      final byteLength = length.value;
      if (byteLength == 0) {
        return '';
      }
      try {
        return utf8.decode(pointer.asTypedList(byteLength));
      } finally {
        _stringFree(pointer, byteLength);
      }
    } finally {
      calloc.free(length);
    }
  }

  @override
  void closeDocument(int handle) {
    _docClose(handle);
    final message = _readLastError();
    if (message.isNotEmpty) {
      throw _errorForFailure('关闭文档失败', message);
    }
  }

  String _readLastError() {
    final length = calloc<Size>();
    Pointer<Uint8> pointer;
    try {
      pointer = _lastError(length);
      if (pointer == nullptr || length.value == 0) {
        return '';
      }
      final byteLength = length.value;
      try {
        return utf8.decode(pointer.asTypedList(byteLength));
      } finally {
        _stringFree(pointer, byteLength);
      }
    } finally {
      calloc.free(length);
    }
  }

  EngineException _errorForFailure(String fallback, [String? message]) {
    final detail = message == null || message.isEmpty ? fallback : message;
    return EngineException(
      code: detail.contains('无效句柄')
          ? EngineErrorCode.invalidHandle
          : detail.contains('范围') || detail.contains('越界')
          ? EngineErrorCode.invalidRange
          : detail.contains('UTF-8') || detail.contains('编码')
          ? EngineErrorCode.encoding
          : detail.contains('I/O') ||
                detail.contains('文件') ||
                detail.contains('路径')
          ? EngineErrorCode.io
          : EngineErrorCode.unknown,
      message: detail,
    );
  }
}
