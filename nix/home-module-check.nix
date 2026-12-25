{
  pkgs,
  home-manager,
  module,
}:
let
  configuration = home-manager.lib.homeManagerConfiguration {
    inherit pkgs;
    modules = [
      module
      {
        home = {
          username = "test";
          homeDirectory = "/home/test";
          stateVersion = "26.11";
          enableNixpkgsReleaseCheck = false;
        };
        programs.check.enable = true;
      }
    ];
  };
in
pkgs.runCommand "home-module-check" { } ''
  test -x ${configuration.activationPackage}/home-path/bin/check
  touch "$out"
''
