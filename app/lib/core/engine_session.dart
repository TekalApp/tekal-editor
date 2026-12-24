import 'package:flutter/foundation.dart';

import 'engine.dart';
import 'errors.dart';
import 'handles.dart';
import 'ffi/library.dart';
import 'ffi/native_api.dart';
import 'ffi_engine.dart';
import '../platform/platform_adapter.dart';
import '../platform/system_platform_adapter.dart';

class EngineSession extends ChangeNotifier {
  EngineSession._(this.engine, this.unavailableReason);

  final EditorEngine engine;
  final String? unavailableReason;

  bool get isAvailable => unavailableReason == null;

  static Future<EngineSession> load({
    EditorEngine? engineOverride,
    PlatformAdapter? platformAdapter,
    String? ffiPath,
  }) async {
    if (engineOverride != null) {
      return EngineSession._(engineOverride, null);
    }

    try {
      final library = await loadTekalFfiLibrary(
        platformAdapter: platformAdapter ?? const SystemPlatformAdapter(),
        explicitPath: ffiPath,
      );
      return EngineSession._(FfiEditorEngine(NativeTekalFfiApi(library)), null);
    } on Object catch (error) {
      return EngineSession._(
        UnavailableEditorEngine(error.toString()),
        'Rust 引擎不可用：$error',
      );
    }
  }

  @override
  void dispose() {
    engine.dispose();
    super.dispose();
  }
}

class UnavailableEditorEngine implements EditorEngine {
  UnavailableEditorEngine(this.message);

  final String message;

  Never _unavailable() => throw EngineUnavailableException(message);

  @override
  Future<DocHandle> openFile(String path) async => _unavailable();

  @override
  Future<int> lineCount(DocHandle document) async => _unavailable();

  @override
  Future<String> readLine(DocHandle document, int line) async => _unavailable();

  @override
  Future<void> closeDocument(DocHandle document) async => _unavailable();

  @override
  void dispose() {}
}
