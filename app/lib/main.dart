import 'package:material_ui/material_ui.dart';

import 'app.dart';
import 'core/engine_session.dart';

Future<void> main() async {
  WidgetsFlutterBinding.ensureInitialized();
  final session = await EngineSession.load();
  runApp(TekalEditorApp(session: session));
}
