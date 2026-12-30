{
  greeting,
  report,
  runCommand,
  word-count,
}:
runCommand "suite"
  {
    nativeBuildInputs = [
      greeting
      report
      word-count
    ];
  }
  ''
    same() {
      [[ $2 == "$3" ]] || {
        printf 'KO %s: %s, not %s\n' "$1" "$2" "$3"
        exit 1
      }
    }
    same greeting "$(greeting)" "hello world"
    same name "$(greeting nix)" "hello nix"
    same count "$(printf 'a b\nc' | word-count)" 3
    same nothing "$(printf ''' | word-count)" 0
    same report "$(report nix)" "hello nix: 2 words"
    touch $out
  ''
