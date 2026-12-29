{ self }:
{ lib, pkgs, ... }:
let
  inherit (self.packages.${pkgs.stdenv.hostPlatform.system}) maki zed-extension;
  installedExtension = {
    force = true;
    source = zed-extension;
  };
in
{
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
