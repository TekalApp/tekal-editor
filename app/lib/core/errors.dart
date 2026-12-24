enum EngineErrorCode {
  unavailable,
  invalidHandle,
  invalidRange,
  encoding,
  regex,
  io,
  cancelled,
  outOfMemory,
  unsupported,
  unknown,
}

class EngineException implements Exception {
  const EngineException({
    required this.code,
    required this.message,
    this.nativeCode,
  });

  final EngineErrorCode code;
  final String message;
  final int? nativeCode;

  @override
  String toString() => 'EngineException(${code.name}, $message)';
}

class EngineUnavailableException extends EngineException {
  const EngineUnavailableException(String message)
    : super(code: EngineErrorCode.unavailable, message: message);
}
