# The console: the dashboard fullscreen in cage on tty1, as the unprivileged user attic-kiosk
# (member of cakeos-attic, so it can reach ctl's socket). There is never a GPU: cage composites
# with pixman and the gpui app renders through Mesa's lavapipe (Vulkan on the CPU), which wgpu
# picks by itself. The output is pinned to 1280x800, the size the apps are laid out for.
#
# cage exits with its client; systemd starts both again, and the dashboard opens on its PIN
# lock as it does at every start.
{
    config,
    lib,
    ...
}:
let
    cfg = config.cakeos.attic;
in
lib.mkIf cfg.kiosk.enable {
    # A normal (uid >= 1000) user, so logind gives the cage session the `user` class and a
    # user manager. As a system user its session was `user-light`: /run/user/<uid> existed
    # without a user manager, switch-to-configuration's user activation failed and every
    # update switch exited 4. It has no password and no SSH key, so nothing logs in as it.
    users.users.attic-kiosk = {
        isNormalUser = true;
        group = "attic-kiosk";
        extraGroups = [
            "cakeos-attic"
            "video"
            "input"
        ];
        home = "/var/lib/attic-kiosk";
        createHome = true;
        description = "CakeOS Attic dashboard";
    };
    users.groups.attic-kiosk = { };

    services.cage = {
        enable = true;
        user = "attic-kiosk";
        program = cfg.kiosk.program;
        # No client-side decorations: there is one window and it is the screen.
        extraArguments = [ "-d" ];
        environment = {
            WLR_RENDERER = "pixman";
            WLR_NO_HARDWARE_CURSORS = "1";
            VK_ICD_FILENAMES = "/run/opengl-driver/share/vulkan/icd.d/lvp_icd.x86_64.json";
        };
    };

    # tty1 is the kiosk's. cage-tty1 conflicts with getty@tty1, and a switch starts
    # getty.target again (which wants getty@tty1), so an update used to stop the dashboard
    # and leave a login prompt.
    systemd.services."getty@tty1".enable = false;
    systemd.services."autovt@tty1".enable = false;

    systemd.services."cage-tty1" = {
        # The DRM device has to exist before cage looks for it.
        wants = [ "systemd-udev-settle.service" ];
        after = [ "systemd-udev-settle.service" ];
        # A kiosk never gives up on its screen.
        startLimitIntervalSec = 0;
        serviceConfig = {
            Restart = "always";
            RestartSec = 2;
            RestartSteps = 5;
            RestartMaxDelaySec = 60;
        };
    };

    # virtio-gpu's connector. Proxmox's VirtIO-GPU display may offer other modes first.
    boot.kernelParams = [ "video=Virtual-1:1280x800" ];

    hardware.graphics.enable = true;
}