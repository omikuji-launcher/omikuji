{
  description = "Mitsuki flake";

  inputs = {
    nixpkgs.url = "https://channels.nixos.org/nixos-unstable/nixexprs.tar.zst";
    flake-parts.url = "github:hercules-ci/flake-parts";
    rust-overlay = {
      url = "github:oxalica/rust-overlay";
      inputs.nixpkgs.follows = "nixpkgs";
    };
  };

  outputs = inputs@{ self, flake-parts, ... }:
    flake-parts.lib.mkFlake { inherit inputs; } {
      systems = [ "x86_64-linux" "aarch64-linux" "aarch64-darwin" "x86_64-darwin" ];

      perSystem = { config, self', inputs', pkgs, system, ... }: {
        _module.args.pkgs = import inputs.nixpkgs {
          inherit system;
          overlays = [
            (import inputs.rust-overlay)
            (final: prev: {
              mitsuki = final.callPackage ./packaging/nix/package { };
              mitsuki-unwrapped = final.callPackage ./packaging/nix/package/unwrapped.nix { flakeRoot = self; };
            })
          ];
          config = { };
        };

        devShells.default = import ./packaging/nix/shell.nix { inherit pkgs; };

        packages = {
          mitsuki = pkgs.mitsuki;
          mitsuki-unwrapped = pkgs.mitsuki-unwrapped;
          default = self'.packages.mitsuki;
        };
      };

      flake.homeModules = {
        mitsuki = import ./packaging/nix/module.nix self;
        default = self.homeModules.mitsuki;
      };
    };
}
