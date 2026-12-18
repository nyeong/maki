{
  description = "Maki Rust development environment";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    git-hooks.url = "github:cachix/git-hooks.nix";
    git-hooks.inputs.nixpkgs.follows = "nixpkgs";
  };

  outputs =
    {
      self,
      nixpkgs,
      git-hooks,
      ...
    }:
    let
      forAllSystems = nixpkgs.lib.genAttrs [
        "aarch64-darwin"
        "x86_64-darwin"
        "aarch64-linux"
        "x86_64-linux"
      ];
    in
    {
      checks = forAllSystems (
        system:
        let
          pkgs = nixpkgs.legacyPackages.${system};
        in
        {
          pre-commit = git-hooks.lib.${system}.run {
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
        }
      );

      devShells = forAllSystems (
        system:
        let
          pkgs = nixpkgs.legacyPackages.${system};
        in
        {
          default = pkgs.mkShell {
            inherit (self.checks.${system}.pre-commit) shellHook;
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
        }
      );
    };
}
