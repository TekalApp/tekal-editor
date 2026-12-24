import 'dart:io';

import 'platform_adapter.dart';

class SystemPlatformAdapter extends PlatformAdapter {
  const SystemPlatformAdapter();

  @override
  HostPlatform get hostPlatform {
    if (Platform.isWindows) return HostPlatform.windows;
    if (Platform.isLinux) return HostPlatform.linux;
    if (Platform.isMacOS) return HostPlatform.macos;
    throw UnsupportedError('当前桌面平台不受支持：${Platform.operatingSystem}');
  }

  @override
  Map<String, String> get environment => Platform.environment;

  @override
  String get executableDirectory =>
      File(Platform.resolvedExecutable).parent.absolute.path;

  @override
  String get workingDirectory => Directory.current.absolute.path;
}
