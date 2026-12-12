{
  lib,
  osConfig,
  inputs,
  ...
}:

# starship in haiiro: hecate's prompt-line settings. `programs.starship` itself
# (enable + nushell integration) is in modules/home/shell/nushell.nix; this only
# adds `settings`, so the two do not fight.
let
  settings = "${inputs.hecate}/nix/haiiro/starship/starship.nix";
in
{
  config = lib.mkIf (osConfig.cakeos.desktop == "hecate" && builtins.pathExists settings) {
    programs.starship.settings = import settings;
  };
}
