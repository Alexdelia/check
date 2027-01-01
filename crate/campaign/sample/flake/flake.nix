{
  description = "3 packages, 2 hosts and their checks";

  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixpkgs-unstable";

  outputs =
    { nixpkgs, self }:
    let
      system = "x86_64-linux";
      pkgs = nixpkgs.legacyPackages.${system};
      host =
        name:
        nixpkgs.lib.nixosSystem {
          inherit system;
          modules = [
            ./host/base.nix
            (./host + "/${name}.nix")
          ];
        };
    in
    {
      packages.${system} = {
        greeting = pkgs.callPackage ./package/greeting.nix { };
        report = pkgs.callPackage ./package/report.nix {
          inherit (self.packages.${system}) greeting word-count;
        };
        word-count = pkgs.callPackage ./package/word-count.nix { };
      };

      nixosConfigurations = {
        desk = host "desk";
        server = host "server";
      };

      checks.${system} = {
        host = pkgs.callPackage ./host/check.nix { inherit (self) nixosConfigurations; };
        suite = pkgs.callPackage ./package/check.nix {
          inherit (self.packages.${system}) greeting report word-count;
        };
      };
    };
}
