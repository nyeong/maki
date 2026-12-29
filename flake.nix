{
  description = "Maki Rust development environment";

  inputs = {
    flake-parts.url = "github:hercules-ci/flake-parts";
    flake-parts.inputs.nixpkgs-lib.follows = "nixpkgs";
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    rust-overlay.url = "github:oxalica/rust-overlay";
    rust-overlay.inputs.nixpkgs.follows = "nixpkgs";
    git-hooks.url = "github:cachix/git-hooks.nix";
    git-hooks.inputs.nixpkgs.follows = "nixpkgs";
  };

  outputs =
    inputs@{ self, flake-parts, ... }:
    flake-parts.lib.mkFlake { inherit inputs; } {
      systems = [
        "aarch64-darwin"
        "x86_64-darwin"
        "aarch64-linux"
        "x86_64-linux"
      ];
      flake.homeManagerModules = {
        maki-helix = import ./editors/helix/home-manager.nix { inherit self; };
        maki-zed = import ./editors/zed/home-manager.nix { inherit self; };
      };

      perSystem =
        {
          config,
          pkgs,
          system,
          ...
        }:
        {
          packages = import ./editors/packages.nix {
            inherit pkgs;
            inherit (inputs) rust-overlay;
            src = self.outPath;
            rev = self.rev or "HEAD";
          };
          checks.pre-commit = inputs.git-hooks.lib.${system}.run {
            src = ./.;
            hooks = {
              nixfmt = {
                enable = true;
                args = [ "--check" ];
              };
              rustfmt = {
                enable = true;
                package = pkgs.rustfmt;
                entry = "${pkgs.rustfmt}/bin/rustfmt --edition 2024 --check";
                pass_filenames = true;
              };
              docs-consistency = {
                enable = true;
                name = "Check staged changes against docs/";
                entry = "${pkgs.python3}/bin/python3 scripts/check-docs.py";
                always_run = true;
                pass_filenames = false;
              };
            };
          };

          devShells.default = pkgs.mkShell {
            inherit (config.checks.pre-commit) shellHook;
            packages = with pkgs; [
              cargo
              clippy
              git
              nodejs
              python3
              rust-analyzer
              rustc
              rustfmt
              tree-sitter
            ];
          };
        };
    };
}
