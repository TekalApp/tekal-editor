extension type const DocHandle(int value) {
  static const invalid = DocHandle(0);

  bool get isValid => value != 0;
}
