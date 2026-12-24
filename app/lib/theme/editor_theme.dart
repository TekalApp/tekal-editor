import 'package:material_ui/material_ui.dart';

@immutable
class EditorThemeTokens extends ThemeExtension<EditorThemeTokens> {
  const EditorThemeTokens({
    required this.surface,
    required this.surfaceAlt,
    required this.border,
    required this.text,
    required this.textDim,
    required this.accent,
    required this.accentForeground,
    required this.selection,
    required this.currentLine,
    required this.error,
    required this.warning,
    required this.success,
    required this.rowHeight,
    required this.gap,
    required this.radius,
  });

  final Color surface;
  final Color surfaceAlt;
  final Color border;
  final Color text;
  final Color textDim;
  final Color accent;
  final Color accentForeground;
  final Color selection;
  final Color currentLine;
  final Color error;
  final Color warning;
  final Color success;
  final double rowHeight;
  final double gap;
  final double radius;

  @override
  EditorThemeTokens copyWith({
    Color? surface,
    Color? surfaceAlt,
    Color? border,
    Color? text,
    Color? textDim,
    Color? accent,
    Color? accentForeground,
    Color? selection,
    Color? currentLine,
    Color? error,
    Color? warning,
    Color? success,
    double? rowHeight,
    double? gap,
    double? radius,
  }) {
    return EditorThemeTokens(
      surface: surface ?? this.surface,
      surfaceAlt: surfaceAlt ?? this.surfaceAlt,
      border: border ?? this.border,
      text: text ?? this.text,
      textDim: textDim ?? this.textDim,
      accent: accent ?? this.accent,
      accentForeground: accentForeground ?? this.accentForeground,
      selection: selection ?? this.selection,
      currentLine: currentLine ?? this.currentLine,
      error: error ?? this.error,
      warning: warning ?? this.warning,
      success: success ?? this.success,
      rowHeight: rowHeight ?? this.rowHeight,
      gap: gap ?? this.gap,
      radius: radius ?? this.radius,
    );
  }

  @override
  EditorThemeTokens lerp(EditorThemeTokens? other, double t) {
    if (other == null) return this;
    return EditorThemeTokens(
      surface: Color.lerp(surface, other.surface, t)!,
      surfaceAlt: Color.lerp(surfaceAlt, other.surfaceAlt, t)!,
      border: Color.lerp(border, other.border, t)!,
      text: Color.lerp(text, other.text, t)!,
      textDim: Color.lerp(textDim, other.textDim, t)!,
      accent: Color.lerp(accent, other.accent, t)!,
      accentForeground: Color.lerp(
        accentForeground,
        other.accentForeground,
        t,
      )!,
      selection: Color.lerp(selection, other.selection, t)!,
      currentLine: Color.lerp(currentLine, other.currentLine, t)!,
      error: Color.lerp(error, other.error, t)!,
      warning: Color.lerp(warning, other.warning, t)!,
      success: Color.lerp(success, other.success, t)!,
      rowHeight: lerpDouble(rowHeight, other.rowHeight, t),
      gap: lerpDouble(gap, other.gap, t),
      radius: lerpDouble(radius, other.radius, t),
    );
  }
}

ThemeData buildEditorTheme(Brightness brightness) {
  final isDark = brightness == Brightness.dark;
  final scheme = ColorScheme.fromSeed(
    seedColor: const Color(0xFF356A83),
    brightness: brightness,
  );
  final tokens = isDark
      ? EditorThemeTokens(
          surface: const Color(0xFF171C21),
          surfaceAlt: const Color(0xFF20272E),
          border: const Color(0xFF39434D),
          text: const Color(0xFFE4E9ED),
          textDim: const Color(0xFF9BA8B3),
          accent: const Color(0xFF78B7D4),
          accentForeground: const Color(0xFF10232D),
          selection: const Color(0xFF2E5368),
          currentLine: const Color(0xFF232D35),
          error: const Color(0xFFF2A3A3),
          warning: const Color(0xFFE9C46A),
          success: const Color(0xFF8AC7A1),
          rowHeight: 22,
          gap: 8,
          radius: 6,
        )
      : EditorThemeTokens(
          surface: const Color(0xFFF8FAFB),
          surfaceAlt: const Color(0xFFEDF2F5),
          border: const Color(0xFFCDD8DF),
          text: const Color(0xFF1D2A33),
          textDim: const Color(0xFF5D6F7C),
          accent: const Color(0xFF2D6F8E),
          accentForeground: const Color(0xFFFFFFFF),
          selection: const Color(0xFFC7E2EF),
          currentLine: const Color(0xFFE9F1F5),
          error: const Color(0xFFA83232),
          warning: const Color(0xFF8A6400),
          success: const Color(0xFF2E7045),
          rowHeight: 22,
          gap: 8,
          radius: 6,
        );

  return ThemeData(
    useMaterial3: true,
    colorScheme: scheme,
    scaffoldBackgroundColor: tokens.surface,
    canvasColor: tokens.surface,
    dividerColor: tokens.border,
    extensions: <ThemeExtension<dynamic>>[tokens],
    menuTheme: MenuThemeData(
      style: MenuStyle(
        backgroundColor: WidgetStatePropertyAll<Color>(tokens.surface),
        surfaceTintColor: WidgetStatePropertyAll<Color>(Colors.transparent),
      ),
    ),
    menuBarTheme: MenuBarThemeData(
      style: MenuStyle(
        backgroundColor: WidgetStatePropertyAll<Color>(tokens.surfaceAlt),
        surfaceTintColor: WidgetStatePropertyAll<Color>(Colors.transparent),
      ),
    ),
  );
}

EditorThemeTokens editorTokens(BuildContext context) {
  return Theme.of(context).extension<EditorThemeTokens>() ??
      buildEditorTheme(Brightness.light).extension<EditorThemeTokens>()!;
}

double lerpDouble(double start, double end, double t) =>
    start + (end - start) * t;
