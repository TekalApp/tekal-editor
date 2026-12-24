import 'handles.dart';

abstract class EditorEngine {
  Future<DocHandle> openFile(String path);

  Future<int> lineCount(DocHandle document);

  Future<String> readLine(DocHandle document, int line);

  Future<void> closeDocument(DocHandle document);

  void dispose();
}
