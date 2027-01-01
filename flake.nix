{
  description = "check runner for the touched scope of a repository, every verdict cached by content";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixpkgs-unstable";

    crane.url = "github:ipetkov/crane";

    rust-overlay = {
      url = "github:oxalica/rust-overlay";
      inputs.nixpkgs.follows = "nixpkgs";
    };

    home-manager = {
      url = "github:nix-community/home-manager/release-26.11";
      inputs.nixpkgs.follows = "nixpkgs";
    };
  };

  outputs =
    {
      self,
      nixpkgs,
      crane,
      rust-overlay,
      home-manager,
      ...
    }:
    let
      inherit (nixpkgs) lib;
      systemList = [
        "x86_64-linux"
        "aarch64-linux"
      ];
      eachSystem = build: lib.genAttrs systemList (system: build nixpkgs.legacyPackages.${system});
      packageFor =
        system:
        (self.packages.${system}
          or (throw "check has no package for ${system}, only for ${toString systemList}")
        ).default;
      toolchainFor =
        pkgs: (rust-overlay.lib.mkRustBin { } pkgs).fromRustupToolchainFile ./dx/rust/rust-toolchain.toml;
      craneFor = pkgs: (crane.mkLib pkgs).overrideToolchain (_: toolchainFor pkgs);
      checkFor = system: (self.packages.${system} or { default = null; }).default;
      build = import ./nix/build.nix { inherit checkFor; };
    in
    {
      packages = eachSystem (pkgs: {
        default = import ./nix/package.nix {
          inherit pkgs;
          craneLib = craneFor pkgs;
        };
      });

      devShells = eachSystem (pkgs: {
        default = import ./nix/shell.nix {
          inherit pkgs;
          toolchain = toolchainFor pkgs;
        };
      });

      checks = eachSystem (pkgs: {
        build = import ./nix/build-check.nix {
          inherit build pkgs;
          module = self.flakeModules.default;
        };
        default =
          (build {
            inherit pkgs;
            shell = self.devShells.${pkgs.stdenv.hostPlatform.system}.default;
            src = ./.;
            vendor = (craneFor pkgs).vendorCargoDeps { src = ./.; };
            argumentList = [
              "--skip"
              "nix-flake"
            ];
          }).sandbox;
        home-module = import ./nix/home-module-check.nix {
          inherit pkgs home-manager;
          module = self.homeModules.default;
        };
      });

      formatter = eachSystem (pkgs: pkgs.nixfmt-tree);

      homeModules.default = import ./nix/home-module.nix { inherit packageFor; };

      flakeModules.default = import ./nix/flake-module.nix { inherit build; };

      lib = import ./nix/former-library.nix { inherit nixpkgs packageFor; } // {
        inherit build;
        evalModule = import ./nix/eval-module.nix { inherit build; };
      };
    };
}
