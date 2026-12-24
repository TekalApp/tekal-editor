import 'package:flutter_test/flutter_test.dart';
import 'package:tekal_editor/core/errors.dart';
import 'package:tekal_editor/core/ffi/native_api.dart';
import 'package:tekal_editor/core/ffi_engine.dart';
import 'package:tekal_editor/core/handles.dart';

class _FakeFfiApi implements TekalFfiApi {
  final List<String> calls = <String>[];
  final Map<int, List<String>> documents = <int, List<String>>{
    7: ['第一行', '第二行'],
  };
  int nextHandle = 7;
  bool failOpen = false;

  @override
  DocHandle openFile(String path) {
    calls.add('open:$path');
    if (failOpen) {
      throw const EngineException(code: EngineErrorCode.io, message: '测试打开失败');
    }
    return DocHandle(nextHandle++);
  }

  @override
  int lineCount(int handle) {
    calls.add('count:$handle');
    return documents[handle]!.length;
  }

  @override
  String readLine(int handle, int line) {
    calls.add('read:$handle:$line');
    return documents[handle]![line];
  }

  @override
  void closeDocument(int handle) {
    calls.add('close:$handle');
    documents.remove(handle);
  }
}

void main() {
  test('FFI 引擎覆盖打开、行数、读行和关闭', () async {
    final api = _FakeFfiApi();
    final engine = FfiEditorEngine(api);

    final document = await engine.openFile('/test/sample.txt');
    expect(document, const DocHandle(7));
    expect(await engine.lineCount(document), 2);
    expect(await engine.readLine(document, 1), '第二行');
    await engine.closeDocument(document);

    expect(api.calls, [
      'open:/test/sample.txt',
      'count:7',
      'read:7:1',
      'close:7',
    ]);
  });

  test('关闭后的句柄不能继续读取', () async {
    final engine = FfiEditorEngine(_FakeFfiApi());
    final document = await engine.openFile('/test/sample.txt');
    await engine.closeDocument(document);

    await expectLater(
      engine.readLine(document, 0),
      throwsA(
        isA<EngineException>().having(
          (error) => error.code,
          'code',
          EngineErrorCode.invalidHandle,
        ),
      ),
    );
  });

  test('释放引擎会关闭剩余文档', () async {
    final api = _FakeFfiApi();
    final engine = FfiEditorEngine(api);
    await engine.openFile('/test/sample.txt');

    engine.dispose();

    expect(api.calls.where((call) => call.startsWith('close:')), hasLength(1));
  });

  test('原生错误映射为 Dart 异常且不泄漏句柄', () async {
    final api = _FakeFfiApi()..failOpen = true;
    final engine = FfiEditorEngine(api);

    await expectLater(
      engine.openFile('/missing.txt'),
      throwsA(
        isA<EngineException>().having(
          (error) => error.code,
          'code',
          EngineErrorCode.io,
        ),
      ),
    );
    await expectLater(
      engine.lineCount(const DocHandle(7)),
      throwsA(isA<EngineException>()),
    );
  });
}
