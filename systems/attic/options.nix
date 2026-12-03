# The appliance's own options. The system is the same on every install, so these are not
# per-machine settings (those live in /var/lib/cakeos-attic, read at runtime): they say which
# appliance programs are built in, for the flake and for the VM test.
#
# The appliance crates land over several waves. Each one is picked up as soon as its Nix file
# exists (appliance/nix/<crate>.nix, else appliance/crates/<crate>/package.nix), and the parts
# of the system that run it stay off until then.
{
    config,
    lib,
    pkgs,
    ...
}:
let
    crate =
        name:
        let
            shared = ../../appliance/nix + "/${name}.nix";
            own = ../../appliance/crates + "/${name}/package.nix";
        in
        if builtins.pathExists shared then
            pkgs.callPackage shared { }
        else if builtins.pathExists own then
            pkgs.callPackage own { }
        else
            null;

    cfg = config.cakeos.attic;
in
{
    options.cakeos.attic = {
        stateDir = lib.mkOption {
            type = lib.types.str;
            default = "/var/lib/cakeos-attic";
            readOnly = true;
            description = "Per-machine state: settings.toml, secrets.env, pin.hash, atticd/.";
        };

        runDir = lib.mkOption {
            type = lib.types.str;
            default = "/run/cakeos-attic";
            readOnly = true;
            description = "Where cakeos-attic-settings renders the service configs, at boot and on Apply.";
        };

        packages = {
            settings = lib.mkOption {
                type = lib.types.package;
                default = crate "settings";
                defaultText = lib.literalExpression "pkgs.callPackage ../../appliance/nix/settings.nix { }";
                description = "cakeos-attic-settings: validates settings.toml and renders /run/cakeos-attic.";
            };
            ctl = lib.mkOption {
                type = lib.types.nullOr lib.types.package;
                default = crate "ctl";
                defaultText = lib.literalMD "the ctl crate, once it has a Nix file";
                description = "cakeos-attic-ctl, the root daemon behind the dashboard. null runs without it.";
            };
            update = lib.mkOption {
                type = lib.types.nullOr lib.types.package;
                default = crate "update";
                defaultText = lib.literalMD "the update crate, once it has a Nix file";
                description = "cakeos-attic-update, the update check and Discord notifier. null runs without it.";
            };
            dash = lib.mkOption {
                type = lib.types.nullOr lib.types.package;
                default = crate "dash";
                defaultText = lib.literalMD "the dash crate, once it has a Nix file";
                description = "cakeos-attic-dash, the dashboard the kiosk shows. null leaves the kiosk off.";
            };
        };

        kiosk = {
            enable = lib.mkOption {
                type = lib.types.bool;
                default = cfg.packages.dash != null;
                defaultText = lib.literalExpression "config.cakeos.attic.packages.dash != null";
                description = "Run the dashboard fullscreen in cage on tty1.";
            };
            program = lib.mkOption {
                type = lib.types.str;
                default = lib.getExe' cfg.packages.dash "cakeos-attic-dash";
                defaultText = lib.literalExpression ''lib.getExe' config.cakeos.attic.packages.dash "cakeos-attic-dash"'';
                description = "What cage runs. The VM test swaps in a stand-in until the dashboard exists.";
            };
        };
    };
}