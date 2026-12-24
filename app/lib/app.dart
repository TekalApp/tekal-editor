import 'package:material_ui/material_ui.dart';

import 'core/engine_session.dart';
import 'platform/system_platform_adapter.dart';
import 'theme/editor_theme.dart';
import 'ui/shell/editor_shell.dart';

class TekalEditorApp extends StatefulWidget {
  const TekalEditorApp({super.key, required this.session});

  final EngineSession session;

  @override
  State<TekalEditorApp> createState() => _TekalEditorAppState();
}

class _TekalEditorAppState extends State<TekalEditorApp> {
  ThemeMode _themeMode = ThemeMode.system;

  @override
  void dispose() {
    widget.session.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    return MaterialApp(
      title: 'Tekal Editor',
      debugShowCheckedModeBanner: false,
      theme: buildEditorTheme(Brightness.light),
      darkTheme: buildEditorTheme(Brightness.dark),
      themeMode: _themeMode,
      home: EditorShell(
        engine: widget.session.engine,
        platform: const SystemPlatformAdapter().hostPlatform,
        engineNotice: widget.session.unavailableReason,
        themeMode: _themeMode,
        onThemeModeChanged: (mode) => setState(() => _themeMode = mode),
      ),
    );
  }
}
