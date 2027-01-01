{ lib }:
{
  check,
  git,
  shell,
  src,
  vendor ? null,
  argumentList ? [ ],
}:
let
  vendorConfig = lib.optionalString (vendor != null) ''
    cp ${vendor}/config.toml "$CARGO_HOME/config.toml"
  '';
in
shell.overrideAttrs {
  name = "check";
  inherit src;
  phases = [ "buildPhase" ];
  buildPhase = ''
    export HOME="$TMPDIR/home" CARGO_HOME="$TMPDIR/cargo" CHECK_SANDBOX=1
    export GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_NOSYSTEM=1
    mkdir -p "$HOME" "$CARGO_HOME"
    ${vendorConfig}
    cp -r "$src" "$TMPDIR/project"
    chmod -R u+w "$TMPDIR/project"
    cd "$TMPDIR/project"
    ${lib.getExe git} init --quiet
    ${lib.getExe git} add --all --force

    set +eu +o pipefail
    eval "''${shellHook:-}"
    set -eu -o pipefail
    cd "$TMPDIR/project"

    if ! CHECK_SHELL=inherit ${lib.getExe check} --full --offline ${lib.escapeShellArgs argumentList} | tee "$TMPDIR/output"; then
      sed -n 's/^log: //p' "$TMPDIR/output" | while IFS= read -r log; do
        printf '\n%s\n' "$log"
        cat "$log"
      done
      exit 1
    fi
    touch "$out"
  '';
}
