import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:tekal_editor/core/engine_session.dart';
import 'package:tekal_editor/core/errors.dart';
import 'package:tekal_editor/core/ffi/library.dart';
import 'package:tekal_editor/platform/platform_adapter.dart';

class _FakePlatform extends PlatformAdapter {
  const _FakePlatform({
    this.environment = const {},
    this.executableDirectory = '/bin',
    this.workingDirectory = '/work',
  });

  final HostPlatform platform = HostPlatform.linux;

  @override
  final Map<String, String> environment;

  @override
  final String executableDirectory;

  @override
  final String workingDirectory;

  @override
  HostPlatform get hostPlatform => platform;
}

void main() {
  test('动态库文件名遵循三平台约定', () {
    expect(ffiLibraryFileName(HostPlatform.linux), 'libtekal_ffi.so');
    expect(ffiLibraryFileName(HostPlatform.macos), 'libtekal_ffi.dylib');
    expect(ffiLibraryFileName(HostPlatform.windows), 'tekal_ffi.dll');
  });

  test('加载顺序为显式路径、环境变量、bundle lib、可执行目录、build 目录', () {
    final candidates = ffiLibraryCandidates(
      platformAdapter: const _FakePlatform(
        environment: {'TEKAL_FFI_PATH': '/env/libtekal_ffi.so'},
      ),
      explicitPath: '/explicit/libtekal_ffi.so',
    );

    expect(candidates[0], '/explicit/libtekal_ffi.so');
    expect(candidates[1], '/env/libtekal_ffi.so');
    expect(candidates[2], '/bin/lib/libtekal_ffi.so');
    expect(candidates[3], '/bin/libtekal_ffi.so');
    expect(candidates[4], '/work/build/libtekal_ffi.so');
  });

  test('真实动态库缺失时返回不可用引擎而不抛出', () async {
    final session = await EngineSession.load(
      platformAdapter: const _FakePlatform(
        executableDirectory: '__missing_executable__',
        workingDirectory: '__missing_work__',
      ),
      ffiPath: '__missing_explicit__/libtekal_ffi.so',
    );

    expect(session.isAvailable, isFalse);
    expect(session.unavailableReason, contains('无法加载'));
    await expectLater(
      session.engine.openFile('/test/sample.txt'),
      throwsA(isA<EngineUnavailableException>()),
    );
    session.dispose();
  });

  test('可用 Rust 库时真实绑定导出符号', () async {
    final libraryFile = File('../target/debug/libtekal_ffi.so');
    final exists = libraryFile.existsSync() && File('/dev/null').existsSync();
    final session = await EngineSession.load(
      platformAdapter: const _FakePlatform(
        executableDirectory: '__missing_executable__',
        workingDirectory: '__missing_work__',
      ),
      ffiPath: libraryFile.absolute.path,
    );

    expect(
      session.isAvailable,
      isTrue,
      reason: session.unavailableReason ?? '',
    );
    if (!exists) {
      session.dispose();
      return;
    }
    final document = await session.engine.openFile('/dev/null');
    expect(await session.engine.lineCount(document), greaterThanOrEqualTo(1));
    expect(await session.engine.readLine(document, 0), isEmpty);
    await session.engine.closeDocument(document);
    session.dispose();
  }, skip: !File('../target/debug/libtekal_ffi.so').existsSync());
}
