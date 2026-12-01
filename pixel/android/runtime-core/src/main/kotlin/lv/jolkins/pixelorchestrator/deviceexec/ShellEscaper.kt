package lv.jolkins.pixelorchestrator.deviceexec

object ShellEscaper {
  fun singleQuote(value: String): String {
    return "'" + value.replace("'", "'\"'\"'") + "'"
  }
}
