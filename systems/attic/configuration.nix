# The CakeOS Attic appliance: nixosConfigurations.cakeos-attic.
#
# One system for every install. Nothing machine-specific is evaluated: it all lives in
# /var/lib/cakeos-attic and is rendered to /run/cakeos-attic at boot (render.nix). That is
# what lets CI build *the* appliance, push it to the cache, and makes an update a download.
#
# It runs as a VM on Proxmox (q35, OVMF, 4 vCPU host, 3 GiB, VirtIO SCSI disk, VirtIO NIC,
# VirtIO-GPU 2D, guest agent) and is installed by the attic installer ISO, whose disk layout
# has to give these labels: ESP "ATTIC-ESP" (vfat) and root "attic-root" (ext4).
#
# Plain nixpkgs only, no flake inputs, so the VM test (test.nix) builds without the desktop's.
{
    lib,
    modulesPath,
    ...
}:
{
    imports = [
        "${modulesPath}/profiles/qemu-guest.nix"
        "${modulesPath}/profiles/minimal.nix"
        ./options.nix
        ./render.nix
        ./network.nix
        ./firewall.nix
        ./atticd.nix
        ./access.nix
        ./nix.nix
        ./ctl.nix
        ./update.nix
        ./kiosk.nix
    ];

    system.stateVersion = "26.05";
    # The store path's name (the host name is empty here: it comes from settings.toml).
    system.name = "cakeos-attic";
    # The mark of an appliance system: cakeos-attic-ctl refuses to switch to a store path
    # without it, so a CakeOS desktop system signed by the same cache can't be applied.
    environment.etc."cakeos-attic-appliance".text = "1\n";
    # No system.configurationRevision: every cakeos commit would then be a new appliance
    # store path, and an "update available" on Discord for a README change.

    boot = {
        loader = {
            systemd-boot = {
                enable = true;
                # Previous generations stay bootable: Roll back's fallback.
                configurationLimit = 5;
                editor = false;
            };
            efi.canTouchEfiVariables = true;
            timeout = 2;
        };
        initrd.availableKernelModules = [
            "virtio_scsi"
            "sd_mod"
            "sr_mod"
        ];
        kernelParams = [ "quiet" ];
        consoleLogLevel = lib.mkDefault 3;
        tmp.cleanOnBoot = true;
    };

    fileSystems = {
        "/" = {
            device = "/dev/disk/by-label/attic-root";
            fsType = "ext4";
            options = [ "noatime" ];
        };
        "/boot" = {
            device = "/dev/disk/by-label/ATTIC-ESP";
            fsType = "vfat";
            options = [
                "fmask=0077"
                "dmask=0077"
            ];
        };
    };
    # The disk has discard=on in Proxmox.
    services.fstrim.enable = true;

    # 3 GiB of RAM and a Rust/Mesa UI: compressed swap in RAM instead of a swap partition.
    zramSwap = {
        enable = true;
        memoryPercent = 50;
    };

    services.qemuGuest.enable = true;

    time.timeZone = "UTC";
    i18n.defaultLocale = "C.UTF-8";

    services.journald.settings.Journal.SystemMaxUse = "200M";

    # The appliance has nothing to ask a person in a terminal but SSH sessions.
    environment.defaultPackages = lib.mkForce [ ];
    # Updates are prebuilt store paths applied with switch-to-configuration
    # (cakeos-attic-update); nixos-rebuild and its Python have nothing to rebuild from.
    system.tools.nixos-rebuild.enable = false;
}