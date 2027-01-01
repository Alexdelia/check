{ build }:
{
  self,
  lib,
  flake-parts-lib,
  ...
}:
{
  options.perSystem = flake-parts-lib.mkPerSystemOption (
    { config, pkgs, ... }:
    {
      options.check = lib.mkOption {
        type = lib.types.submodule {
          imports = [ (import ./module.nix { inherit build; }) ];
          config = {
            _module.args.pkgs = pkgs;
            src = lib.mkDefault self.outPath;
          };
        };
        default = { };
        description = "checks of the repository";
      };
      config = {
        checks.check = config.check.build.sandbox;
        formatter = lib.mkDefault config.check.build.formatter;
      };
    }
  );
}
