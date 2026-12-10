# Decky Loader in Steam's gamepad UI (hecate's programs.hecate.gaming.decky), on by default
# with the gaming group (David, 2026-12-10). Plugins run as the primary user, as on a Deck
# and as tried on David's PC (G11). Guarded on the option existing, so a hecate lock from
# before it still evaluates.
{
  lib,
  config,
  options,
  ...
}:
{
  config = lib.optionalAttrs (options.programs.hecate.gaming ? decky) (
    lib.mkIf (config.cakeos.desktop == "hecate" && builtins.elem "gaming" config.cakeos.groups) {
      programs.hecate.gaming.decky = {
        enable = lib.mkDefault true;
        user = lib.mkDefault config.cakeos.primaryUser;
      };
    }
  );
}
