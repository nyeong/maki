{ self }:
{ lib, pkgs, ... }:
let
  inherit (self.packages.${pkgs.stdenv.hostPlatform.system}) maki helix-grammar;
  helixLanguages = builtins.fromTOML (builtins.readFile ./languages.toml);
in
{
  programs.helix = {
    enable = true;
    languages = helixLanguages // {
      language-server = lib.recursiveUpdate helixLanguages.language-server {
        maki-lsp.command = "${maki}/bin/maki";
      };
    };
  };
  xdg.configFile."helix/runtime/grammars/maki.so".source = "${helix-grammar}/maki.so";
  xdg.configFile."helix/runtime/queries/maki/highlights.scm".source = ./queries/maki/highlights.scm;
}
