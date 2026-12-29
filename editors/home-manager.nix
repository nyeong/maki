{ self }:
{ lib, pkgs, ... }:
let
  src = self.outPath;
  packages = self.packages.${pkgs.stdenv.hostPlatform.system};
  inherit (packages) maki;
  helixGrammar = packages.helix-grammar;
  installedExtension = {
    force = true;
    source = packages.zed-extension;
  };
  helixLanguages = builtins.fromTOML (builtins.readFile (src + "/editors/helix/languages.toml"));
in
{
  home.packages = [ maki ];

  programs.helix = {
    enable = true;
    languages = helixLanguages // {
      language-server = lib.recursiveUpdate helixLanguages.language-server {
        maki-lsp.command = "${maki}/bin/maki";
      };
    };
  };
  xdg.configFile."helix/runtime/grammars/maki.so".source = "${helixGrammar}/maki.so";
  xdg.configFile."helix/runtime/queries/maki/highlights.scm".source =
    src + "/editors/helix/queries/maki/highlights.scm";

  programs.zed-editor = {
    enable = true;
    mutableUserSettings = lib.mkDefault true;
    userSettings.lsp.maki-lsp.binary = {
      path = "${maki}/bin/maki";
      arguments = [ "lsp" ];
    };
  };
  home.file."Library/Application Support/Zed/extensions/installed/maki" =
    lib.mkIf pkgs.stdenv.hostPlatform.isDarwin installedExtension;
  xdg.dataFile."zed/extensions/installed/maki" =
    lib.mkIf pkgs.stdenv.hostPlatform.isLinux installedExtension;
}
