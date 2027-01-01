{ pkgs, config }:
let
  inherit (pkgs.stdenv.hostPlatform) system;
  absent = "check has no package for ${system}, only for linux";
in
{
  inherit config;
  shell = pkgs.mkShellNoCC {
    shellHook = ''
      echo '${absent}: no check runs here, no git hook is written' >&2
    '';
  };
  formatter = throw absent;
  sandbox = throw absent;
}
