enum HostPlatform { windows, linux, macos }

abstract class PlatformAdapter {
  const PlatformAdapter();

  HostPlatform get hostPlatform;

  Map<String, String> get environment;

  String get executableDirectory;

  String get workingDirectory;
}
