{ build }:
pkgs: module:
(pkgs.lib.evalModules {
  modules = [
    (import ./module.nix { inherit build; })
    { _module.args.pkgs = pkgs; }
    module
  ];
}).config.build
