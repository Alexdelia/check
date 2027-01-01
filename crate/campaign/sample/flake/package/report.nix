{
  greeting,
  word-count,
  writeShellScriptBin,
}:
writeShellScriptBin "report" ''
  text=$(${greeting}/bin/greeting "$@")
  printf '%s: %s words\n' "$text" "$(printf '%s' "$text" | ${word-count}/bin/word-count)"
''
