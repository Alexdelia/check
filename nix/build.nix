{ checkFor }:
{
  pkgs,
  src,
  setting ? null,
  shell ? null,
  package ? { },
  hook ? true,
  vendor ? null,
  argumentList ? [ ],
}:
let
  inherit (pkgs) lib;
  isWritten = setting != null;
  rootFile = src + "/check.toml";
  root = builtins.fromTOML (builtins.readFile rootFile);
  isAsked = builtins.pathExists rootFile && root.shell.config or false;
  main = if isWritten then import ./plain-value.nix { inherit lib src; } setting else root;
  config = if isWritten then (pkgs.formats.toml { }).generate "check.toml" main else null;
  check = checkFor pkgs.stdenv.hostPlatform.system;
  runtime = [
    check
  ]
  ++ import ./program-list.nix {
    inherit package pkgs;
    checkMap = import ./check-map.nix {
      inherit lib main;
      root = src;
    };
  };
  ownShell = pkgs.mkShellNoCC {
    packages = runtime;
    shellHook =
      lib.optionalString isWritten "export CHECK_SHELL_CONFIG=${config}\n"
      + lib.optionalString hook (import ./hook-install.nix { inherit lib src; });
  };
  gate = {
    inherit config;
    shell = ownShell;
    formatter = import ./formatter.nix { inherit pkgs runtime; };
    sandbox = import ./sandbox.nix { inherit lib; } {
      inherit
        argumentList
        check
        src
        vendor
        ;
      git = pkgs.gitMinimal;
      shell = if shell == null then ownShell else shell;
    };
  };
in
if isWritten && !isAsked then
  throw ''
    check.lib.build got a setting, and check.toml in the root does not ask for it: nothing would be judged. Write these 3 lines in check.toml, then git add check.toml:
    [shell]
    nix = true
    config = true''
else if !isWritten && isAsked then
  throw "check.toml has config = true below [shell], and check.lib.build got no setting: give setting = { .. }, or take config = true out"
else if check == null then
  import ./absent-check.nix { inherit config pkgs; }
else
  gate
