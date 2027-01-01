{ pkgs, runtime }:
pkgs.writeShellApplication {
  name = "check-format";
  runtimeInputs = runtime;
  text = ''
    scope=()
    for path in "$@"; do scope+=(--file "$path"); done
    exec check --fix --format "''${scope[@]}"
  '';
}
