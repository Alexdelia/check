{ gawk, writeShellScriptBin }:
writeShellScriptBin "word-count" ''
  ${gawk}/bin/awk --file ${./word-count.awk} "$@"
''
