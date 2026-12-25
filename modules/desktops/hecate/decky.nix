# Decky Loader in Steam's gamepad UI (hecate's programs.hecate.gaming.decky), on by default
# with the gaming group (David, 2026-12-10). Plugins run as the primary user, as on a Deck
# and as tried on David's PC (G11), and only root and that user may reach Decky's and Steam's
# debugging ports (RG2 #1, David 2026-12-10): anyone who reaches Decky's port can install a
# root plugin. Guarded on the option existing, so a hecate lock from before it still evaluates.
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
        # nixpkgs' multidict is newer than Decky 3.3.1 declares, which fails its build.
        # Drop this once hecate's package accepts it.
        package = lib.mkDefault (
          options.programs.hecate.gaming.decky.package.default.overridePythonAttrs (old: {
            pythonRelaxDeps = old.pythonRelaxDeps ++ [ "multidict" ];
          })
        );
        user = lib.mkDefault config.cakeos.primaryUser;
        allowedUsers = lib.mkDefault [ config.cakeos.primaryUser ];
      };
    }
  );
}
