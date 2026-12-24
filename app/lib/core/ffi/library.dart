import 'dart:ffi';
import 'dart:io';

import '../../platform/platform_adapter.dart';
import '../../platform/system_platform_adapter.dart';

class FfiLibraryException implements Exception {
  const FfiLibraryException(this.message, {this.attemptedPaths = const []});

  final String message;
  final List<String> attemptedPaths;

  @override
  String toString() => message;
}

String ffiLibraryFileName(HostPlatform platform) {
  return switch (platform) {
    HostPlatform.windows => 'tekal_ffi.dll',
    HostPlatform.linux => 'libtekal_ffi.so',
    HostPlatform.macos => 'libtekal_ffi.dylib',
  };
}

List<String> ffiLibraryCandidates({
  required PlatformAdapter platformAdapter,
  String? explicitPath,
}) {
  final libraryName = ffiLibraryFileName(platformAdapter.hostPlatform);
  final environmentPath = platformAdapter.environment['TEKAL_FFI_PATH'];
  final candidates = <String>[
    if (explicitPath != null && explicitPath.isNotEmpty) explicitPath,
    if (environmentPath != null && environmentPath.isNotEmpty) environmentPath,
    '${platformAdapter.executableDirectory}/lib/$libraryName',
    '${platformAdapter.executableDirectory}/$libraryName',
    '${platformAdapter.workingDirectory}/build/$libraryName',
    '${platformAdapter.workingDirectory}/build/${platformAdapter.hostPlatform.name}/$libraryName',
    '${platformAdapter.workingDirectory}/../target/debug/$libraryName',
    '${platformAdapter.workingDirectory}/../../target/debug/$libraryName',
  ];
  return candidates.toSet().toList(growable: false);
}

Future<DynamicLibrary> loadTekalFfiLibrary({
  PlatformAdapter? platformAdapter,
  String? explicitPath,
}) async {
  final adapter = platformAdapter ?? const SystemPlatformAdapter();
  final candidates = ffiLibraryCandidates(
    platformAdapter: adapter,
    explicitPath: explicitPath,
  );
  final errors = <String>[];

  for (final path in candidates) {
    try {
      if (!File(path).existsSync()) {
        errors.add('$path（不存在）');
        continue;
      }
      return DynamicLibrary.open(path);
    } on Object catch (error) {
      errors.add('$path（$error）');
    }
  }

  throw FfiLibraryException(
    '无法加载 ${ffiLibraryFileName(adapter.hostPlatform)}；'
    '已尝试：${errors.join('；')}',
    attemptedPaths: candidates,
  );
}
