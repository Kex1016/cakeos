# Steam in gamescope ("Steam (gamescope)", `hecate-steam`, its window rule: hecate's
# wayland.windowManager.hecate.gaming.steamSession) with the gaming group, so the session and
# the controller home's `hecate-steam --run` are there (RG2 #5). Guarded on the option
# existing, so a hecate lock from before it still evaluates.
{
  lib,
  osConfig,
  options,
  ...
}:
{
  config =
    lib.optionalAttrs
      (lib.hasAttrByPath [ "wayland" "windowManager" "hecate" "gaming" "steamSession" ] options)
      (
        lib.mkIf (osConfig.cakeos.desktop == "hecate" && builtins.elem "gaming" osConfig.cakeos.groups) {
          wayland.windowManager.hecate.gaming.steamSession.enable = lib.mkDefault true;
        }
      );
}
