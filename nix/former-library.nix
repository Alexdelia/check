{ nixpkgs, packageFor }:
let
  inherit (nixpkgs) lib;
  sandbox = import ./sandbox.nix { inherit lib; };
in
{
  check =
    {
      shell,
      src,
      vendor ? null,
      argumentList ? [ ],
    }:
    lib.warn
      "check.lib.check goes with the next release: (check.lib.build { inherit pkgs src shell; }).sandbox"
      (sandbox {
        inherit
          argumentList
          shell
          src
          vendor
          ;
        check = packageFor shell.system;
        git = nixpkgs.legacyPackages.${shell.system}.gitMinimal;
      });

  package = lib.warn "check.lib.package goes with the next release: inputsFrom = [ (check.lib.build { inherit pkgs; src = ./.; }).shell ]" (
    import ./preset-package.nix
  );
}
